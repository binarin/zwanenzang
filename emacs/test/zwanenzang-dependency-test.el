;;; zwanenzang-dependency-test.el --- Manual dependency UX  -*- lexical-binding: t; -*-

;;; Commentary:

;; Pure Org transition tests: no CLI or network is needed.  The refile
;; tests visit files in a disposable directory, because `org-refile'
;; finds its target by file name.

;;; Code:

(require 'ert)
(require 'zwanenzang)
(require 'zwanenzang-test-helpers)

(defmacro zwanenzang-dependency-test--with-org (&rest body)
  "Run BODY in a scope with two prerequisites and one dependent."
  (declare (indent 0) (debug t))
  `(with-temp-buffer
     (insert "#+TODO: TODO NEXT | DONE CANCEL\n"
             "* Project\n:PROPERTIES:\n:ZWANENZANG: /unused\n"
             ":ZWANENZANG_TRACKER: tracker\n"
             ":ZWANENZANG_KEYWORDS: TODO=next NEXT=agnt DONE=done CANCEL=cncl\n:END:\n"
             "** TODO First\n:PROPERTIES:\n:ZWANENZANG_ID: A\n:ZWANENZANG_NUMBER: ZZ-1\n:END:\n"
             "** DONE Second\n:PROPERTIES:\n:ZWANENZANG_ID: B\n:ZWANENZANG_NUMBER: ZZ-2\n:END:\n"
             "** TODO Dependent\n:PROPERTIES:\n:ZWANENZANG_ID: C\n:ZWANENZANG_NUMBER: ZZ-3\n"
             ":ZWANENZANG_DEPENDS_ON: ZZ-1 ZZ-2\n:END:\n")
     (org-mode)
     (let ((org-log-done nil)
           (org-log-repeat nil)
           (zwanenzang--call (lambda (&rest _) (ert-fail "TODO check called CLI"))))
       (zwanenzang-dependency-test--goto "C")
       ,@body)))

(defun zwanenzang-dependency-test--goto (id)
  "Move to the heading with ticket ID."
  (goto-char (point-min))
  (search-forward (concat ":ZWANENZANG_ID: " id "\n"))
  (org-back-to-heading t))

(defun zwanenzang-dependency-test--snapshot (&rest summaries)
  "Remember SUMMARIES as the current scope's successful read."
  (let ((known (make-hash-table :test #'equal)))
    (dolist (summary summaries)
      (puthash (alist-get 'id summary) summary known))
    (zwanenzang--remember-dependencies
     (zwanenzang--pull-create
      :root (zwanenzang--scope-root) :known known :tracker "tracker"
      :statuses '("next" "agnt" "done" "cncl" "unmapped")))))

(ert-deftest zwanenzang-dependency-refs-compare-by-prefix-and-number ()
  (should (equal (zwanenzang--ticket-number "zz-0042") '("ZZ" . 42)))
  (should (equal (zwanenzang--ticket-number "ZZ-42") '("ZZ" . 42)))
  (should-not (zwanenzang--ticket-number "42"))
  (should-not (zwanenzang--ticket-number "ZZ-4x"))
  (should (equal (zwanenzang--ticket-ref-normalize "zz-0042") "ZZ-42"))
  (should (equal (zwanenzang--ticket-ref-normalize "zz-0") "ZZ-0"))
  (should (equal (zwanenzang--ticket-ref-normalize "junk") "JUNK"))
  (should (equal (sort (list "ZZ-10" "JUNK" "AB-3" "ZZ-9") #'zwanenzang--ticket-ref<)
                 '("AB-3" "ZZ-9" "ZZ-10" "JUNK")))
  (with-temp-buffer
    (org-mode)
    (insert "* T\n:PROPERTIES:\n:ZWANENZANG_DEPENDS_ON: zz-010 ZZ-9 ZZ-0009 ZZ-10\n:END:\n")
    (goto-char (point-min))
    (should (equal (zwanenzang--dependency-refs) '("ZZ-9" "ZZ-10")))))

(ert-deftest zwanenzang-dependency-base-reads-padded-sync-state ()
  (let* ((padded (zwanenzang--tags-hash '("ZZ-0009" "ZZ-0010")))
         (sync `((depends . ,padded))))
    (should (equal (zwanenzang--dependency-base sync '("ZZ-9" "ZZ-10"))
                   (zwanenzang--tags-hash '("ZZ-9" "ZZ-10"))))
    ;; Another set keeps the stored hash, so it still counts as an edit.
    (should (equal (zwanenzang--dependency-base sync '("ZZ-9")) padded))
    (should (equal (zwanenzang--dependency-base sync '("ZZ-9") '("ZZ-10" "ZZ-9"))
                   (zwanenzang--tags-hash '("ZZ-10" "ZZ-9"))))
    (should (eq (zwanenzang--dependency-base nil '("ZZ-9")) :unknown))))

(ert-deftest zwanenzang-dependency-padded-refs-and-numbers-match ()
  (zwanenzang-dependency-test--with-org
    ;; Org numbers written by older clients are padded.
    (zwanenzang-dependency-test--goto "A")
    (org-entry-put nil "ZWANENZANG_NUMBER" "ZZ-0001")
    (zwanenzang-dependency-test--goto "C")
    (org-entry-put nil "ZWANENZANG_DEPENDS_ON" "zz-0001 ZZ-02")
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "TODO"))
    (should (string-match-p "ZZ-1 First: unfinished" org-block-entry-blocking))
    (zwanenzang-dependency-test--goto "A")
    (org-todo "DONE")
    (zwanenzang-dependency-test--goto "C")
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "DONE"))
    ;; A snapshot match is by number as well.
    (org-todo "TODO")
    (org-entry-put nil "ZWANENZANG_DEPENDS_ON" "ZZ-0099")
    (zwanenzang-dependency-test--snapshot
     '((id . "remote") (display . "ZZ-99") (title . "Elsewhere") (status . "done")))
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "DONE"))))

(ert-deftest zwanenzang-dependency-blocks-completion-without-changing-properties ()
  (zwanenzang-dependency-test--with-org
    (let ((before (buffer-string)))
      (org-todo "DONE")
      (should (equal (org-get-todo-state) "TODO"))
      (should (equal before (buffer-string)))
      (should (string-match-p "ZZ-1 First: unfinished" org-block-entry-blocking))
      (should (string-match-p "no tracker snapshot" org-block-entry-blocking))
      (should-not (string-match-p "Second" org-block-entry-blocking)))
    (org-todo "NEXT")
    (should (equal (org-get-todo-state) "NEXT"))
    (org-todo 'none)
    (should-not (org-get-todo-state))
    (org-todo "CANCEL")
    (should-not (org-get-todo-state))))

(ert-deftest zwanenzang-dependency-local-edits-unblock-without-sync-or-automation ()
  (zwanenzang-dependency-test--with-org
    (zwanenzang-dependency-test--goto "A")
    (org-todo "DONE")
    (zwanenzang-dependency-test--goto "C")
    (should (equal (org-get-todo-state) "TODO"))
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "DONE"))
    (zwanenzang-dependency-test--goto "A")
    (org-todo "TODO")
    (zwanenzang-dependency-test--goto "C")
    (should (equal (org-get-todo-state) "DONE"))
    ;; Already completed tickets may change between done keywords.
    (org-todo "CANCEL")
    (should (equal (org-get-todo-state) "CANCEL"))
    (org-todo "TODO")
    (should (equal (org-get-todo-state) "TODO"))))

(ert-deftest zwanenzang-dependency-honors-native-force-and-noblocking ()
  (zwanenzang-dependency-test--with-org
    (org-todo '(64))
    ;; Triple prefix cycles without running blockers.  NEXT is the next
    ;; keyword here; a second forced cycle reaches DONE.
    (when (equal (org-get-todo-state) "NEXT") (org-todo '(64)))
    (should (equal (org-get-todo-state) "DONE"))
    (org-todo "TODO")
    (org-entry-put nil "NOBLOCKING" "t")
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "DONE"))
    (should (equal (org-entry-get nil "ZWANENZANG_DEPENDS_ON") "ZZ-1 ZZ-2"))))

(ert-deftest zwanenzang-dependency-hook-is-scoped-and-property-is-not-inherited ()
  (zwanenzang-dependency-test--with-org
    (goto-char (point-max))
    (insert "*** TODO Ordinary child\n")
    (forward-line -1)
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "DONE"))
    (goto-char (point-max))
    (insert "* TODO Unrelated\n:PROPERTIES:\n:ZWANENZANG_DEPENDS_ON: unknown\n:END:\n")
    (org-back-to-heading t)
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "DONE"))
    ;; A nested scope must not resolve IDs in its outer scope.
    (zwanenzang-dependency-test--goto "C")
    (org-entry-put nil "ZWANENZANG" "/other")
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "TODO"))
    (should (string-match-p "unknown; sync" org-block-entry-blocking))))

(ert-deftest zwanenzang-dependency-snapshot-supports-absent-and-archived-tickets ()
  (zwanenzang-dependency-test--with-org
    (org-entry-put nil "ZWANENZANG_DEPENDS_ON" "ZZ-99")
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "TODO"))
    (zwanenzang-dependency-test--snapshot
     '((id . "remote") (display . "ZZ-99") (title . "Elsewhere")
       (status . "next") (archived . t)))
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "TODO"))
    (should (string-match-p "ZZ-99 Elsewhere: unfinished (next)" org-block-entry-blocking))
    (should (string-match-p "snapshot .* old" org-block-entry-blocking))
    (zwanenzang-dependency-test--snapshot
     '((id . "remote") (display . "ZZ-99") (title . "Elsewhere")
       (status . "cncl") (archived . t)))
    (should (= 1 (length zwanenzang--dependency-snapshots)))
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "DONE"))))

(ert-deftest zwanenzang-dependency-unknown-unmapped-and-tombstoned-are-not-done ()
  (zwanenzang-dependency-test--with-org
    (org-entry-put nil "ZWANENZANG_DEPENDS_ON" "ZZ-97 ZZ-98 ZZ-99")
    (zwanenzang-dependency-test--snapshot
     '((id . "unknown") (display . "ZZ-98") (title . "New status") (status . "unmapped"))
     '((id . "deleted") (display . "ZZ-99") (title . "Deleted")
       (status . "done") (tombstoned . t)))
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "TODO"))
    (should (string-match-p "ZZ-97: unknown ticket" org-block-entry-blocking))
    (should (string-match-p "New status: unmapped status unmapped" org-block-entry-blocking))
    (should (string-match-p "Deleted: tombstoned" org-block-entry-blocking))))

(ert-deftest zwanenzang-dependency-local-state-wins-except-known-tombstone ()
  (zwanenzang-dependency-test--with-org
    (org-entry-put nil "ZWANENZANG_DEPENDS_ON" "ZZ-1")
    (zwanenzang-dependency-test--snapshot
     '((id . "A") (display . "ZZ-1") (status . "done")))
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "TODO"))
    (zwanenzang-dependency-test--goto "A")
    (org-todo "DONE")
    (zwanenzang-dependency-test--goto "C")
    (zwanenzang-dependency-test--snapshot
     '((id . "A") (display . "ZZ-1") (status . "next")))
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "DONE"))
    (org-todo "TODO")
    (zwanenzang-dependency-test--snapshot
     '((id . "A") (display . "ZZ-1") (status . "done") (tombstoned . t)))
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "TODO"))))

(ert-deftest zwanenzang-dependency-duplicate-local-ids-and-cycles-block-naturally ()
  (zwanenzang-dependency-test--with-org
    (org-entry-put nil "ZWANENZANG_DEPENDS_ON" "ZZ-3")
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "TODO"))
    (org-entry-put nil "ZWANENZANG_DEPENDS_ON" "ZZ-1")
    (goto-char (point-max))
    (insert "** DONE Duplicate\n:PROPERTIES:\n:ZWANENZANG_ID: A\n:END:\n")
    (zwanenzang-dependency-test--goto "C")
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "TODO"))
    (should (string-match-p "duplicate headings" org-block-entry-blocking))))

(ert-deftest zwanenzang-dependency-snapshot-is-invalidated-by-scope-changes ()
  (zwanenzang-dependency-test--with-org
    (org-entry-put nil "ZWANENZANG_DEPENDS_ON" "ZZ-99")
    (zwanenzang-dependency-test--snapshot
     '((id . "remote") (display . "ZZ-99") (status . "done")))
    (let ((root (zwanenzang--scope-root)))
      (org-entry-put root "ZWANENZANG" "/changed")
      (should-not (zwanenzang--dependency-snapshot root))
      (org-todo "DONE")
      (should (equal (org-get-todo-state) "TODO"))
      (org-entry-put root "ZWANENZANG" "/unused")
      (org-entry-put root "ZWANENZANG_TRACKER" "different")
      (should-not (zwanenzang--dependency-snapshot root)))))

(ert-deftest zwanenzang-dependency-requires-human-facing-ticket-ids ()
  (zwanenzang-dependency-test--with-org
    (zwanenzang-dependency-test--goto "A")
    (org-todo "DONE")
    (zwanenzang-dependency-test--goto "C")
    (org-entry-put nil "ZWANENZANG_DEPENDS_ON" "A")
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "TODO"))
    (should (string-match-p "expected a ticket ID" org-block-entry-blocking))
    (org-entry-put nil "ZWANENZANG_DEPENDS_ON" "ZZ-1")
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "DONE"))))

(ert-deftest zwanenzang-dependency-snapshot-resolves-number-to-local-stable-id ()
  (zwanenzang-dependency-test--with-org
    (zwanenzang-dependency-test--goto "A")
    (org-entry-delete nil "ZWANENZANG_NUMBER")
    (org-todo "DONE")
    (zwanenzang-dependency-test--goto "C")
    (org-entry-put nil "ZWANENZANG_DEPENDS_ON" "ZZ-1")
    (zwanenzang-dependency-test--snapshot
     '((id . "A") (display . "ZZ-1") (status . "next")))
    (org-todo "DONE")
    (should (equal (org-get-todo-state) "DONE"))))

;;;; Editing commands

(defconst zwanenzang-dependency-test--summaries
  '(((id . "A") (number . 1) (display . "ZZ-1") (title . "First") (status . "todo")
     (kind . :null) (tags) (depends_on))
    ((id . "B") (number . 2) (display . "ZZ-2") (title . "Second") (status . "done")
     (kind . :null) (tags) (depends_on))
    ((id . "C") (number . 3) (display . "ZZ-3") (title . "Dependent") (status . "todo")
     (kind . :null) (tags) (depends_on "A"))
    ;; D depends on C and E on D: either would make a cycle.
    ((id . "D") (number . 4) (display . "ZZ-4") (title . "Direct dependent")
     (status . "todo") (kind . :null) (tags) (depends_on "C"))
    ((id . "E") (number . 5) (display . "ZZ-5") (title . "Indirect dependent")
     (status . "todo") (kind . :null) (tags) (depends_on "D"))
    ((id . "F") (number . :null) (display . "01M0F") (title . "Unnumbered")
     (status . "todo") (kind . :null) (tags) (depends_on))
    ((id . "G") (number . 7) (display . "ZZ-7") (title . "Archived") (status . "todo")
     (kind . :null) (tags) (depends_on) (archived . t))
    ((id . "H") (number . 8) (display . "ZZ-8") (title . "Tombstoned") (status . "todo")
     (kind . :null) (tags) (depends_on) (tombstoned . t))
    ((id . "J") (number . 10) (display . "ZZ-10") (title . "Tenth") (status . "agnt")
     (kind . "bug") (tags "ready_for_agent" "ui") (depends_on)))
  "Tracker summaries the editing command tests list.")

(defmacro zwanenzang-dependency-test--with-tracker (&rest body)
  "Run BODY on the dependent heading of a scope with a fake `list --all'.
`calls' holds the CLI argument lists, newest first."
  (declare (indent 0) (debug t))
  `(with-temp-buffer
     (insert "* Project\n:PROPERTIES:\n:ZWANENZANG: " temporary-file-directory "\n:END:\n"
             "** TODO First\n:PROPERTIES:\n:ZWANENZANG_ID: A\n:ZWANENZANG_NUMBER: ZZ-1\n:END:\n"
             "** TODO Dependent\n:PROPERTIES:\n:ZWANENZANG_ID: C\n:ZWANENZANG_NUMBER: ZZ-3\n"
             ":ZWANENZANG_DEPENDS_ON: zz-0001\n:END:\nBody.\n*** Notes\nMore.\n")
     (org-mode)
     (let* ((calls nil)
            (zwanenzang--call
             (lambda (_dir args &optional _input)
               (push args calls)
               (if (equal args '("list" "--all"))
                   `((tickets . ,zwanenzang-dependency-test--summaries))
                 (ert-fail (format "unexpected CLI call %S" args))))))
       (zwanenzang-dependency-test--goto "C")
       ,@body)))

(defmacro zwanenzang-dependency-test--choosing (choice &rest body)
  "Run BODY answering completion with CHOICE; bind `table' to what was offered."
  (declare (indent 1) (debug t))
  `(let (table)
     (ignore table)
     (cl-letf (((symbol-function 'completing-read)
                (lambda (_prompt collection &rest _)
                  (setq table collection)
                  ,choice)))
       ,@body)))

(ert-deftest zwanenzang-add-dependency-offers-only-valid-tickets ()
  (zwanenzang-dependency-test--with-tracker
    (zwanenzang-dependency-test--choosing "ZZ-10 Tenth"
      (let ((before (buffer-string)))
        ;; From a plain heading below the ticket.
        (search-forward "*** Notes")
        (zwanenzang-add-dependency)
        (should (equal calls '(("list" "--all"))))
        ;; Self, current (padded) prerequisites, cycles, unnumbered, archived
        ;; and tombstoned tickets are left out; done tickets stay.
        (should (equal (all-completions "" table) '("ZZ-2 Second" "ZZ-10 Tenth")))
        (should (equal (all-completions "ZZ-1" table) '("ZZ-10 Tenth")))
        (let ((metadata (completion-metadata "" table nil)))
          (should (eq (completion-metadata-get metadata 'category) 'zwanenzang-ticket))
          (should (equal (substring-no-properties
                          (funcall (completion-metadata-get metadata 'annotation-function)
                                   "ZZ-10 Tenth"))
                         "  agnt bug :ready_for_agent:ui:"))
          (should (equal (substring-no-properties
                          (funcall (completion-metadata-get metadata 'annotation-function)
                                   "ZZ-2 Second"))
                         "  done")))
        ;; Only the property changes; an existing spelling is kept.
        (zwanenzang-dependency-test--goto "C")
        (should (equal (org-entry-get nil "ZWANENZANG_DEPENDS_ON") "zz-0001 ZZ-10"))
        (should (equal (buffer-string)
                       (replace-regexp-in-string
                        "ZWANENZANG_DEPENDS_ON: zz-0001$"
                        "ZWANENZANG_DEPENDS_ON: zz-0001 ZZ-10" before)))))))

(ert-deftest zwanenzang-add-dependency-sorts-numerically-and-needs-a-ticket ()
  (zwanenzang-dependency-test--with-tracker
    (org-entry-put nil "ZWANENZANG_DEPENDS_ON" "ZZ-10")
    (zwanenzang-dependency-test--choosing "ZZ-2 Second"
      (zwanenzang-add-dependency))
    (should (equal (org-entry-get nil "ZWANENZANG_DEPENDS_ON") "ZZ-2 ZZ-10"))
    ;; Nothing left to offer.
    (zwanenzang-dependency-test--choosing (ert-fail "offered nothing")
      (org-entry-put nil "ZWANENZANG_DEPENDS_ON" "ZZ-1 ZZ-2 ZZ-10")
      (should-error (zwanenzang-add-dependency) :type 'user-error))
    ;; A heading the tracker does not know is refused before any prompt.
    (org-entry-put nil "ZWANENZANG_ID" "UNKNOWN")
    (zwanenzang-dependency-test--choosing (ert-fail "prompted")
      (should-error (zwanenzang-add-dependency) :type 'user-error))
    (goto-char (point-min))
    (should-error (zwanenzang-add-dependency) :type 'user-error)))

(ert-deftest zwanenzang-add-dependency-works-when-narrowed-below-the-ticket ()
  (zwanenzang-dependency-test--with-tracker
    (search-forward "*** Notes")
    (org-narrow-to-subtree)
    (zwanenzang-dependency-test--choosing "ZZ-2 Second"
      (zwanenzang-add-dependency))
    (should (buffer-narrowed-p))
    (widen)
    (zwanenzang-dependency-test--goto "C")
    (should (equal (org-entry-get nil "ZWANENZANG_DEPENDS_ON") "zz-0001 ZZ-2"))))

(ert-deftest zwanenzang-remove-dependency-offers-current-prerequisites ()
  (zwanenzang-dependency-test--with-tracker
    (org-entry-put nil "ZWANENZANG_DEPENDS_ON" "zz-0001 ZZ-99 ZZ-1")
    (zwanenzang-dependency-test--choosing "ZZ-1 First"
      (zwanenzang-remove-dependency)
      ;; Known titles are shown; unknown numbers are offered as they are.
      (should (equal (all-completions "" table) '("ZZ-1 First" "ZZ-99")))
      (should (equal (substring-no-properties
                      (funcall (completion-metadata-get (completion-metadata "" table nil)
                                                        'annotation-function)
                               "ZZ-1 First"))
                     "  todo")))
    ;; Every spelling of the number goes.
    (should (equal (org-entry-get nil "ZWANENZANG_DEPENDS_ON") "ZZ-99"))
    (zwanenzang-dependency-test--choosing "ZZ-99"
      (zwanenzang-remove-dependency))
    (should-not (org-entry-get nil "ZWANENZANG_DEPENDS_ON"))
    (zwanenzang-dependency-test--choosing (ert-fail "prompted")
      (should-error (zwanenzang-remove-dependency) :type 'user-error))))

;;;; Related tickets

(ert-deftest zwanenzang-add-related-offers-other-tickets ()
  (zwanenzang-dependency-test--with-tracker
    (org-entry-put nil "ZWANENZANG_RELATED" "zz-0002")
    (zwanenzang-dependency-test--choosing "ZZ-4 Direct dependent"
      (search-forward "*** Notes")
      (zwanenzang-add-related)
      (should (equal calls '(("list" "--all"))))
      ;; Self, current (padded) related tickets, unnumbered, archived and
      ;; tombstoned tickets are left out; relations make no cycles, so
      ;; dependents and prerequisites stay.
      (should (equal (all-completions "" table)
                     '("ZZ-1 First" "ZZ-4 Direct dependent" "ZZ-5 Indirect dependent"
                       "ZZ-10 Tenth")))
      (should (eq (completion-metadata-get (completion-metadata "" table nil) 'category)
                  'zwanenzang-ticket)))
    (zwanenzang-dependency-test--goto "C")
    (should (equal (org-entry-get nil "ZWANENZANG_RELATED") "zz-0002 ZZ-4"))
    (should (equal (org-entry-get nil "ZWANENZANG_DEPENDS_ON") "zz-0001"))))

(ert-deftest zwanenzang-remove-related-offers-current-related-tickets ()
  (zwanenzang-dependency-test--with-tracker
    (org-entry-put nil "ZWANENZANG_RELATED" "zz-0002 ZZ-99 ZZ-2")
    (zwanenzang-dependency-test--choosing "ZZ-2 Second"
      (zwanenzang-remove-related)
      (should (equal (all-completions "" table) '("ZZ-2 Second" "ZZ-99"))))
    (should (equal (org-entry-get nil "ZWANENZANG_RELATED") "ZZ-99"))
    (zwanenzang-dependency-test--choosing "ZZ-99"
      (zwanenzang-remove-related))
    (should-not (org-entry-get nil "ZWANENZANG_RELATED"))
    (should (equal (org-entry-get nil "ZWANENZANG_DEPENDS_ON") "zz-0001"))
    (zwanenzang-dependency-test--choosing (ert-fail "prompted")
      (should-error (zwanenzang-remove-related) :type 'user-error))))

(ert-deftest zwanenzang-add-related-ref-edits-the-given-heading-only ()
  (zwanenzang-dependency-test--with-org
    (let ((heading (point-marker))
          (zwanenzang--call (lambda (&rest _) (ert-fail "called the CLI"))))
      (goto-char (point-min))
      (should (zwanenzang-add-related-ref heading "zz-0002"))
      (should (= (point) (point-min)))
      ;; Another spelling of a number already there adds nothing.
      (should-not (zwanenzang-add-related-ref heading "ZZ-2"))
      (should (zwanenzang-add-related-ref heading "ZZ-10"))
      (should (equal (org-entry-get heading "ZWANENZANG_RELATED") "ZZ-2 ZZ-10"))
      (should (equal (org-entry-get heading "ZWANENZANG_DEPENDS_ON") "ZZ-1 ZZ-2"))
      (should-error (zwanenzang-add-related-ref heading "ZZ-3"))
      (should-error (zwanenzang-add-related-ref heading "not a number"))
      (should-error (zwanenzang-add-related-ref (point-min) "ZZ-1"))
      (should (equal (org-entry-get heading "ZWANENZANG_RELATED") "ZZ-2 ZZ-10")))))

(defconst zwanenzang-dependency-test--related-known
  '(((id . "A") (number . 1) (display . "ZZ-1"))
    ((id . "B") (number . 2) (display . "ZZ-2"))
    ((id . "C") (number . 3) (display . "ZZ-3"))
    ((id . "N") (number . :null) (display . "01M0N"))
    ((id . "T") (number . 9) (display . "ZZ-9") (tombstoned . t)))
  "Tracker summaries for the related push tests.")

(defun zwanenzang-dependency-test--related-heading (id base &optional shown)
  "Ticket heading ID whose related set was last synced as BASE.
It shows SHOWN in ZWANENZANG_RELATED, or nothing."
  (concat "** TODO " id "\n:PROPERTIES:\n:ZWANENZANG_ID: " id "\n"
          (if shown (format ":ZWANENZANG_RELATED: %s\n" shown) "")
          (format ":ZWANENZANG_SYNC: status=todo title=%s tags=%s related=%s parent=- nest=-\n"
                  (zwanenzang--hash id) (zwanenzang--tags-hash nil)
                  (zwanenzang--tags-hash base))
          ":ZWANENZANG_DESC_HASH: " (zwanenzang--hash "") "\n:END:\n"))

(defun zwanenzang-dependency-test--related-plan (headings related)
  "The plan for ticket HEADINGS given the tracker's RELATED sets.
RELATED is an alist of ticket id and related ids."
  (with-temp-buffer
    (insert "#+TODO: TODO | DONE\n* Root\n:PROPERTIES:\n:ZWANENZANG: /t\n:END:\n"
            (apply #'concat headings))
    (org-mode)
    (goto-char (point-min))
    (outline-next-heading)
    (let* ((case-fold-search nil)
           (root (zwanenzang--heading-marker))
           (scanned (plist-get (zwanenzang--scan-all root) :headings))
           (known (make-hash-table :test #'equal))
           (entries (mapcar (lambda (h)
                              (let ((id (plist-get h :id)))
                                `((ticket (id . ,id) (display . ,id) (title . ,id)
                                          (status . "todo") (tags) (parent . :null)
                                          (related . ,(alist-get id related nil nil #'equal))
                                          (archived . :false) (tombstoned . :false)
                                          (documents)))))
                            scanned)))
      (dolist (summary zwanenzang-dependency-test--related-known)
        (puthash (alist-get 'id summary) summary known))
      (let ((plan (zwanenzang--plan-push scanned nil entries '(("todo" . "TODO")) known)))
        (list (mapcar (lambda (c) (list (alist-get 'op c) (alist-get 'ticket c)
                                        (alist-get 'to (alist-get 'data c))))
                      (reverse (zwanenzang--plan-changes plan)))
              (mapcar (lambda (m) (list (org-entry-get (nth 0 m) "ZWANENZANG_ID")
                                        (nth 1 m) (nth 2 m)))
                      (reverse (zwanenzang--plan-mirrors plan))))))))

(ert-deftest zwanenzang-related-plan-sends-the-difference-and-keeps-unnumbered-links ()
  ;; A had B and N, an unnumbered ticket Org cannot show; Org now lists C.
  (pcase-let ((`(,changes ,mirrors)
               (zwanenzang-dependency-test--related-plan
                (list (zwanenzang-dependency-test--related-heading "A" '("ZZ-2") "zz-0003"))
                '(("A" "B" "N") ("B" "A") ("N" "A")))))
    (should (equal changes '(("unrelate" "A" "B") ("relate" "A" "C"))))
    ;; B and C have no heading here: nothing to mirror.
    (should-not mirrors))
  ;; Unedited, the property is left to pull even when it differs.
  (should-not (car (zwanenzang-dependency-test--related-plan
                    (list (zwanenzang-dependency-test--related-heading "A" '("ZZ-2") "ZZ-2"))
                    '(("A" "C"))))))

(ert-deftest zwanenzang-related-plan-mirrors-into-edited-other-ends-only ()
  ;; A adds B and C.  B has its own related edit, so it gets A as well;
  ;; C has none and waits for the pull.
  (pcase-let ((`(,changes ,mirrors)
               (zwanenzang-dependency-test--related-plan
                (list (zwanenzang-dependency-test--related-heading "A" nil "ZZ-2 ZZ-3")
                      (zwanenzang-dependency-test--related-heading "B" nil "ZZ-3")
                      (zwanenzang-dependency-test--related-heading "C" nil))
                nil)))
    (should (equal changes '(("relate" "A" "B") ("relate" "A" "C") ("relate" "B" "C"))))
    (should (equal mirrors '(("B" "relate" "ZZ-1"))))))

(ert-deftest zwanenzang-related-plan-refuses-what-the-tracker-would ()
  (dolist (shown '("ZZ-1" "ZZ-9" "ZZ-77"))
    (should-error (zwanenzang-dependency-test--related-plan
                   (list (zwanenzang-dependency-test--related-heading "A" nil shown))
                   nil)
                  :type 'user-error)))

(ert-deftest zwanenzang-related-displays-leave-out-unnumbered-tickets ()
  (let ((known (make-hash-table :test #'equal)))
    (dolist (summary zwanenzang-dependency-test--related-known)
      (puthash (alist-get 'id summary) summary known))
    (should (equal (zwanenzang--related-displays '((related "C" "N" "A")) known)
                   '("ZZ-1" "ZZ-3")))))

;;;; Epics and execution plans

(defconst zwanenzang-dependency-test--epic-org
  (concat "* Scope\n:PROPERTIES:\n:ZWANENZANG: tracker\n:END:\n"
          "** TODO Epic A :PROJ:EPIC:\n:PROPERTIES:\n:ZWANENZANG_ID: EA\n:ZWANENZANG_NUMBER: ZZ-1\n:END:\n"
          "*** TODO Ticket\n:PROPERTIES:\n:ZWANENZANG_ID: T\n:ZWANENZANG_NUMBER: ZZ-5\n:END:\n"
          "**** TODO Child\n:PROPERTIES:\n:ZWANENZANG_ID: C\n:ZWANENZANG_NUMBER: ZZ-6\n:END:\n"
          "*** TODO Second\n:PROPERTIES:\n:ZWANENZANG_ID: S\n:ZWANENZANG_NUMBER: ZZ-7\n:END:\n"
          "*** Notes\n"
          "** TODO Epic B :PROJ:EPIC:\n:PROPERTIES:\n:ZWANENZANG_ID: EB\n:ZWANENZANG_NUMBER: ZZ-2\n:END:\n"
          "** TODO Draft epic :PROJ:EPIC:\n:PROPERTIES:\n:ZWANENZANG_ID: ED\n:END:\n"
          "*** TODO Draft child\n:PROPERTIES:\n:ZWANENZANG_ID: D\n:ZWANENZANG_NUMBER: ZZ-8\n:END:\n"
          "** TODO Plan :PROJ:CUR:\n:PROPERTIES:\n:ZWANENZANG_ID: P\n:ZWANENZANG_NUMBER: ZZ-3\n:END:\n"
          "*** This week\n"
          "** TODO Plan two :PROJ:CUR:\n:PROPERTIES:\n:ZWANENZANG_ID: Q\n:ZWANENZANG_NUMBER: ZZ-4\n:END:\n"
          "** TODO Plain\n:PROPERTIES:\n:ZWANENZANG_ID: R\n:ZWANENZANG_NUMBER: ZZ-9\n:END:\n"
          "* Elsewhere\n** Outside epic :PROJ:EPIC:\n:PROPERTIES:\n:ZWANENZANG_NUMBER: ZZ-1\n:END:\n"
          "*** TODO Loose\n:PROPERTIES:\n:ZWANENZANG_ID: L\n:END:\n"
          "** Outside plan :PROJ:CUR:\n")
  "A scope with two epics, an unpublished epic, two plans and a plain
ticket, then PROJ headings outside any scope.")

(defmacro zwanenzang-dependency-test--with-epics (&rest body)
  "Run BODY in a visited file holding `zwanenzang-dependency-test--epic-org'.
`file' is its name.  The CLI must not be called."
  (declare (indent 0) (debug t))
  `(zwanenzang-test-with-dir dir
     (let* ((file (expand-file-name "epics.org" dir))
            (org-log-refile nil)
            (org-refile-use-cache nil)
            (org-bookmark-names-plist nil)
            (zwanenzang--call (lambda (&rest _) (ert-fail "called the CLI")))
            (buf (progn (with-temp-file file (insert zwanenzang-dependency-test--epic-org))
                        (find-file-noselect file))))
       (unwind-protect
           (with-current-buffer buf
             (ignore file)
             ,@body)
         (with-current-buffer buf (set-buffer-modified-p nil))
         (kill-buffer buf)))))

(defun zwanenzang-dependency-test--title-pos (title)
  "The position of the heading titled TITLE."
  (save-excursion
    (goto-char (point-min))
    (re-search-forward (format "^\\*+ \\(?:TODO \\)?%s\\(?: +:[^\n]*\\)?$" (regexp-quote title)))
    (line-beginning-position)))

(defun zwanenzang-dependency-test--refile (what target &optional arg)
  "Refile the heading titled WHAT under the one titled TARGET, with prefix ARG."
  (goto-char (zwanenzang-dependency-test--title-pos what))
  (org-refile arg nil (list target buffer-file-name nil
                            (zwanenzang-dependency-test--title-pos target))))

(defun zwanenzang-dependency-test--related (id)
  "The ZWANENZANG_RELATED of ticket ID."
  (org-entry-get (org-find-property "ZWANENZANG_ID" id) "ZWANENZANG_RELATED"))

(defun zwanenzang-dependency-test--parent (id)
  "The title of the heading directly above ticket ID."
  (save-excursion
    (goto-char (org-find-property "ZWANENZANG_ID" id))
    (org-up-heading-safe)
    (org-get-heading t t t t)))

(ert-deftest zwanenzang-refile-from-epic-into-plan-relates-the-moved-ticket ()
  (zwanenzang-dependency-test--with-epics
    (zwanenzang-dependency-test--refile "Ticket" "Plan")
    (should (equal (zwanenzang-dependency-test--parent "T") "Plan"))
    (should (equal (zwanenzang-dependency-test--related "T") "ZZ-1"))
    ;; Only the moved heading: its child came along and stays unlinked.
    (should (equal (zwanenzang-dependency-test--parent "C") "Ticket"))
    (should-not (zwanenzang-dependency-test--related "C"))
    (should-not (zwanenzang-dependency-test--related "EA"))
    (should-not (zwanenzang-dependency-test--related "P"))
    ;; A plain heading inside the plan counts as the plan.
    (zwanenzang-dependency-test--refile "Second" "This week")
    (should (equal (zwanenzang-dependency-test--parent "S") "This week"))
    (should (equal (zwanenzang-dependency-test--related "S") "ZZ-1"))))

(ert-deftest zwanenzang-refile-links-only-from-epic-to-plan ()
  (zwanenzang-dependency-test--with-epics
    ;; Plan to plan.
    (zwanenzang-dependency-test--refile "Ticket" "Plan")
    (zwanenzang-dependency-test--refile "Ticket" "Plan two")
    (should (equal (zwanenzang-dependency-test--parent "T") "Plan two"))
    (should (equal (zwanenzang-dependency-test--related "T") "ZZ-1"))
    ;; Epic to epic, epic to a plain ticket, and a ticket with no project.
    (zwanenzang-dependency-test--refile "Second" "Epic B")
    (should-not (zwanenzang-dependency-test--related "S"))
    (zwanenzang-dependency-test--refile "Second" "Plain")
    (should-not (zwanenzang-dependency-test--related "S"))
    (zwanenzang-dependency-test--refile "Second" "Plan")
    (should-not (zwanenzang-dependency-test--related "S"))
    ;; Plan back to the epic.
    (zwanenzang-dependency-test--refile "Second" "Epic A")
    (should-not (zwanenzang-dependency-test--related "S"))))

(ert-deftest zwanenzang-refile-ignores-non-tickets-drafts-and-other-scopes ()
  (zwanenzang-dependency-test--with-epics
    ;; Not a ticket heading.
    (zwanenzang-dependency-test--refile "Notes" "Plan")
    (should (equal (org-entry-get (zwanenzang-dependency-test--title-pos "Notes")
                                  "ZWANENZANG_RELATED")
                   nil))
    ;; An epic without a number cannot be linked.
    (zwanenzang-dependency-test--refile "Draft child" "Plan")
    (should (equal (zwanenzang-dependency-test--parent "D") "Plan"))
    (should-not (zwanenzang-dependency-test--related "D"))
    ;; Outside any scope, and out of the scope.
    (zwanenzang-dependency-test--refile "Loose" "Outside plan")
    (should-not (zwanenzang-dependency-test--related "L"))
    (zwanenzang-dependency-test--refile "Ticket" "Outside plan")
    (should (equal (zwanenzang-dependency-test--parent "T") "Outside plan"))
    (should-not (zwanenzang-dependency-test--related "T"))
    ;; Disabled.
    (let ((zwanenzang-link-epic-on-refile nil))
      (zwanenzang-dependency-test--refile "Second" "Plan"))
    (should-not (zwanenzang-dependency-test--related "S"))))

(ert-deftest zwanenzang-refile-tag-names-are-options ()
  (zwanenzang-dependency-test--with-epics
    (let ((zwanenzang-epic-tag "CUR")
          (zwanenzang-plan-tag "EPIC"))
      (zwanenzang-dependency-test--refile "Ticket" "Plan")
      (should-not (zwanenzang-dependency-test--related "T"))
      (zwanenzang-dependency-test--refile "Ticket" "Epic B")
      (should (equal (zwanenzang-dependency-test--related "T") "ZZ-3")))))

(ert-deftest zwanenzang-refile-copy-and-goto-add-no-link ()
  (zwanenzang-dependency-test--with-epics
    (let ((before (buffer-string)))
      ;; C-u only visits the target.
      (zwanenzang-dependency-test--refile "Ticket" "Plan" '(4))
      (should (= (point) (zwanenzang-dependency-test--title-pos "Plan")))
      (should (equal (buffer-string) before)))
    ;; Copies, by `org-refile-copy' and by C-3.
    (goto-char (zwanenzang-dependency-test--title-pos "Ticket"))
    (cl-letf (((symbol-function 'org-refile-get-location)
               (lambda (&rest _)
                 (list "Plan" buffer-file-name nil
                       (zwanenzang-dependency-test--title-pos "Plan")))))
      (org-refile-copy))
    (zwanenzang-dependency-test--refile "Second" "Plan" 3)
    (should (= (length (org-map-entries t "ZWANENZANG_ID=\"T\"")) 2))
    (should (= (length (org-map-entries t "ZWANENZANG_ID=\"S\"")) 2))
    (should-not (string-match-p "ZWANENZANG_RELATED" (buffer-string)))))

(ert-deftest zwanenzang-refile-region-links-each-top-heading ()
  (zwanenzang-dependency-test--with-epics
    (let ((transient-mark-mode t))
      (goto-char (zwanenzang-dependency-test--title-pos "Ticket"))
      (push-mark (zwanenzang-dependency-test--title-pos "Notes") t t)
      (org-refile nil nil (list "Plan" buffer-file-name nil
                                (zwanenzang-dependency-test--title-pos "Plan"))))
    (should (equal (zwanenzang-dependency-test--parent "T") "Plan"))
    (should (equal (zwanenzang-dependency-test--parent "S") "Plan"))
    (should (equal (zwanenzang-dependency-test--related "T") "ZZ-1"))
    (should (equal (zwanenzang-dependency-test--related "S") "ZZ-1"))
    (should-not (zwanenzang-dependency-test--related "C"))
    (should-not (zwanenzang-dependency-test--related "P"))
    (should-not (zwanenzang-dependency-test--related "Q"))))

(ert-deftest zwanenzang-refile-across-files-links-within-one-tracker-only ()
  (zwanenzang-dependency-test--with-epics
    (let* ((other (expand-file-name "other.org" (file-name-directory file)))
           (obuf (progn (with-temp-file other
                          (insert "* Other\n:PROPERTIES:\n:ZWANENZANG: elsewhere\n:END:\n"
                                  "** TODO Other plan :PROJ:CUR:\n"))
                        (find-file-noselect other))))
      (unwind-protect
          (progn
            (goto-char (zwanenzang-dependency-test--title-pos "Ticket"))
            (org-refile nil nil
                        (list "Other plan" other nil
                              (with-current-buffer obuf
                                (zwanenzang-dependency-test--title-pos "Other plan"))))
            (should-not (org-find-property "ZWANENZANG_ID" "T"))
            (with-current-buffer obuf
              (should (org-find-property "ZWANENZANG_ID" "T"))
              (should-not (zwanenzang-dependency-test--related "T"))))
        (with-current-buffer obuf (set-buffer-modified-p nil))
        (kill-buffer obuf)))))

(ert-deftest zwanenzang-refile-to-epic-moves-the-ticket-back ()
  (zwanenzang-dependency-test--with-epics
    (zwanenzang-dependency-test--refile "Ticket" "Plan")
    ;; From the child's body: the command acts on the nearest ticket.
    (goto-char (org-find-property "ZWANENZANG_ID" "T"))
    (zwanenzang-dependency-test--choosing (ert-fail "prompted")
      (zwanenzang-refile-to-epic))
    (should (equal (zwanenzang-dependency-test--parent "T") "Epic A"))
    (should (equal (zwanenzang-dependency-test--parent "C") "Ticket"))
    (should (equal (zwanenzang-dependency-test--related "T") "ZZ-1"))))

(ert-deftest zwanenzang-refile-to-epic-asks-among-several-epics ()
  (zwanenzang-dependency-test--with-epics
    (zwanenzang-dependency-test--refile "Ticket" "Plan")
    (goto-char (org-find-property "ZWANENZANG_ID" "T"))
    ;; A plan, a plain ticket and an unknown number are not epics.
    (org-entry-put nil "ZWANENZANG_RELATED" "zz-0002 ZZ-1 ZZ-3 ZZ-9 ZZ-99")
    (zwanenzang-dependency-test--choosing "ZZ-2 Epic B"
      (zwanenzang-refile-to-epic)
      (should (equal (all-completions "" table) '("ZZ-1 Epic A" "ZZ-2 Epic B"))))
    (should (equal (zwanenzang-dependency-test--parent "T") "Epic B"))
    (should (equal (zwanenzang-dependency-test--related "T")
                   "zz-0002 ZZ-1 ZZ-3 ZZ-9 ZZ-99"))))

(ert-deftest zwanenzang-refile-to-epic-without-epic-changes-nothing ()
  (zwanenzang-dependency-test--with-epics
    (goto-char (org-find-property "ZWANENZANG_ID" "R"))
    (org-entry-put nil "ZWANENZANG_RELATED" "ZZ-3")
    (let ((before (buffer-string))
          (inhibit-message t))
      (zwanenzang-dependency-test--choosing (ert-fail "prompted")
        (should (equal (zwanenzang-refile-to-epic)
                       "zwanenzang: ZZ-9 Plain has no related epic in this scope")))
      (should (equal (buffer-string) before)))
    (goto-char (zwanenzang-dependency-test--title-pos "Scope"))
    (should-error (zwanenzang-refile-to-epic) :type 'user-error)))

(provide 'zwanenzang-dependency-test)
;;; zwanenzang-dependency-test.el ends here
