;;; zwanenzang-archive-test.el --- Refusing to archive open child tickets  -*- lexical-binding: t; -*-

;;; Commentary:

;; The sync and the check that run before `org-archive-subtree' moves
;; anything.  A stand-in for the CLI answers `list --all', the sync is
;; recorded rather than run, the tracker directory is an empty disposable
;; one, and Org's archive hook is off, so nothing is sent.

;;; Code:

(require 'ert)
(require 'org-archive)
(require 'zwanenzang)
(require 'zwanenzang-test-helpers)

(defconst zwanenzang-test--archive-org
  (concat "#+TODO: TODO NEXT | DONE CNCL\n"
          "* Project\n:PROPERTIES:\n:ZWANENZANG: %s\n:END:\n"
          "** DONE Parent\n:PROPERTIES:\n:ZWANENZANG_ID: P\n:ZWANENZANG_NUMBER: ZZ-1\n:END:\n"
          "*** Notes\n"
          "**** TODO Kid\n:PROPERTIES:\n:ZWANENZANG_ID: K\n:ZWANENZANG_NUMBER: ZZ-2\n:END:\n"
          "*** DONE Finished\n:PROPERTIES:\n:ZWANENZANG_ID: F\n:ZWANENZANG_NUMBER: ZZ-3\n:END:\n"
          "** Grouping\n"
          "*** TODO Open\n:PROPERTIES:\n:ZWANENZANG_ID: O\n:ZWANENZANG_NUMBER: ZZ-4\n:END:\n"
          "*** TODO Draft\n"
          "** TODO Leaf\n:PROPERTIES:\n:ZWANENZANG_ID: L\n:ZWANENZANG_NUMBER: ZZ-5\n:END:\n"
          "* Personal\n** DONE Chore\n*** TODO Step\n")
  "A scope with a finished parent over an open child, under a grouping
heading, a grouping heading with an open and a new ticket, and an open
leaf ticket; then headings outside any scope.  %s is the tracker.")

(defmacro zwanenzang-test--with-archive-scope (statuses &rest body)
  "Run BODY in a visited Org file whose scope's tracker knows STATUSES.
STATUSES is an alist of ticket id and tracker status, or `unreadable'
for a CLI that fails.  `calls' holds the CLI arguments seen, `synced'
the scope names synced before archiving.  Org's archive hook is off and
archives go to a sibling file."
  (declare (indent 1) (debug (form body)))
  `(zwanenzang-test-with-dir dir
     (let* ((tracker (expand-file-name "tracker" dir))
            (file (expand-file-name "scope.org" dir))
            (org-archive-location "%s_archive::")
            (org-archive-hook nil)
            (org-archive-save-context-info nil)
            (calls nil)
            (synced nil)
            (statuses ,statuses)
            (zwanenzang--call
             (lambda (_dir args &optional _input)
               (push args calls)
               (cond
                ((eq statuses 'unreadable) (user-error "zwanenzang: CLI unreachable"))
                ((equal args '("list" "--all"))
                 `((tickets . ,(mapcar (lambda (s) `((id . ,(car s)) (status . ,(cdr s))))
                                       statuses))))
                (t (ert-fail (format "unexpected CLI call %S" args))))))
            buf)
       (make-directory tracker)
       (with-temp-file file (insert (format zwanenzang-test--archive-org tracker)))
       (setq buf (find-file-noselect file))
       (unwind-protect
           (cl-letf (((symbol-function 'zwanenzang--archive-sync)
                      (lambda (root)
                        (push (org-with-wide-buffer (zwanenzang--scope-name root)) synced))))
             (with-current-buffer buf ,@body))
         (dolist (b (list buf (get-file-buffer (concat file "_archive"))))
           (when (buffer-live-p b)
             (with-current-buffer b (set-buffer-modified-p nil))
             (kill-buffer b)))))))

(defun zwanenzang-test--archive-goto (title)
  "Move to the heading titled TITLE."
  (goto-char (point-min))
  (re-search-forward (format "^\\*+ \\(?:[A-Z]+ \\)?%s$" (regexp-quote title)))
  (org-back-to-heading t))

(defun zwanenzang-test--archive-file ()
  "The archive file's buffer, or nil when nothing was archived."
  (get-file-buffer (concat buffer-file-name "_archive")))

(defun zwanenzang-test--archive-refused (title)
  "Archive TITLE, expect a refusal and an untouched buffer; return the message."
  (zwanenzang-test--archive-goto title)
  (let* ((before (buffer-string))
         (modified (buffer-modified-p))
         (err (should-error (org-archive-subtree) :type 'user-error)))
    (should (equal before (buffer-string)))
    (should (eq modified (buffer-modified-p)))
    (should-not (zwanenzang-test--archive-file))
    (should-not (file-exists-p (concat buffer-file-name "_archive")))
    (cadr err)))

(ert-deftest zwanenzang-archive-refuses-open-child-below-finished-parent ()
  (zwanenzang-test--with-archive-scope '(("P" . "done") ("K" . "agnt") ("F" . "done"))
    (let ((message (zwanenzang-test--archive-refused "Parent")))
      (should (string-match-p "ZZ-2 Kid (agnt)" message))
      (should-not (string-match-p "ZZ-1\\|ZZ-3" message))
      (should (string-match-p "Finish them, cancel them or move them out first" message)))))

(ert-deftest zwanenzang-archive-refuses-grouping-heading-with-open-tickets ()
  (zwanenzang-test--with-archive-scope '(("O" . "todo"))
    (let ((message (zwanenzang-test--archive-refused "Grouping")))
      ;; A new ticket counts too, by its keyword.
      (should (string-match-p "ZZ-4 Open (todo), Draft (TODO)" message)))))

(ert-deftest zwanenzang-archive-check-passes-finished-children ()
  ;; Finished by the tracker (Org still shows TODO) or by an unpushed done
  ;; keyword (the tracker still says agnt): the archive goes ahead.
  (zwanenzang-test--with-archive-scope '(("K" . "cncl") ("F" . "agnt"))
    (zwanenzang-test--archive-goto "Parent")
    (org-archive-subtree)
    (should-not (org-find-property "ZWANENZANG_ID" "P"))
    (should-not (org-find-property "ZWANENZANG_ID" "K"))
    (with-current-buffer (zwanenzang-test--archive-file)
      (should (org-find-property "ZWANENZANG_ID" "K")))))

(ert-deftest zwanenzang-archive-check-leaves-the-archived-heading-alone ()
  ;; An open leaf ticket has nothing below it; archiving it closes it.
  (zwanenzang-test--with-archive-scope '(("L" . "agnt"))
    (zwanenzang-test--archive-goto "Leaf")
    (org-archive-subtree)
    (should-not (org-find-property "ZWANENZANG_ID" "L"))
    ;; Nothing below, so the tracker is not even read.
    (should-not calls)))

(ert-deftest zwanenzang-archive-check-falls-back-to-keywords ()
  (zwanenzang-test--with-archive-scope 'unreadable
    (should (string-match-p "ZZ-2 Kid (TODO)"
                            (zwanenzang-test--archive-refused "Parent")))
    (should calls))
  ;; With the child closed locally, an unreachable CLI does not block.
  (zwanenzang-test--with-archive-scope 'unreadable
    (zwanenzang-test--archive-goto "Kid")
    (org-todo "DONE")
    (zwanenzang-test--archive-goto "Parent")
    (org-archive-subtree)
    (should-not (org-find-property "ZWANENZANG_ID" "K"))))

(ert-deftest zwanenzang-archive-check-ignores-headings-outside-scopes ()
  (zwanenzang-test--with-archive-scope '()
    (zwanenzang-test--archive-goto "Chore")
    (org-archive-subtree)
    (should-not calls)
    (with-current-buffer (zwanenzang-test--archive-file)
      (goto-char (point-min))
      (should (re-search-forward "TODO Step" nil t)))
    (should-not synced)))

(ert-deftest zwanenzang-archive-syncs-the-scope-first ()
  (zwanenzang-test--with-archive-scope '(("L" . "agnt"))
    (zwanenzang-test--archive-goto "Leaf")
    (org-archive-subtree)
    (should (equal synced '("Project")))
    ;; The next command syncs again.
    (zwanenzang-test--archive-goto "Kid")
    (org-todo "DONE")
    (zwanenzang-test--archive-goto "Parent")
    (org-archive-subtree)
    (should-not (org-find-property "ZWANENZANG_ID" "P"))
    (should (equal synced '("Project" "Project")))))

(ert-deftest zwanenzang-archive-refused-sync-leaves-the-subtree ()
  (zwanenzang-test--with-archive-scope '(("L" . "agnt"))
    (cl-letf (((symbol-function 'zwanenzang--archive-sync)
               (lambda (_root) (user-error "zwanenzang: not archived: sync refused: synthetic"))))
      (should (string-match-p "sync refused: synthetic"
                              (zwanenzang-test--archive-refused "Leaf"))))
    (should-not calls)))

(ert-deftest zwanenzang-archive-finds-the-heading-again-after-the-sync ()
  ;; A pull that inserts and rewrites text around the heading: the archive
  ;; still takes the heading it was asked for.
  (zwanenzang-test--with-archive-scope '(("L" . "agnt"))
    (cl-letf (((symbol-function 'zwanenzang--archive-sync)
               (lambda (_root)
                 (save-excursion
                   (zwanenzang-test--archive-goto "Leaf")
                   (delete-region (point) (zwanenzang--subtree-end (point)))
                   (insert "** TODO Pulled\n:PROPERTIES:\n:ZWANENZANG_ID: N\n:END:\n"
                           "** TODO Leaf\n:PROPERTIES:\n:ZWANENZANG_ID: L\n:END:\n")))))
      (zwanenzang-test--archive-goto "Leaf")
      (org-archive-subtree))
    (should-not (org-find-property "ZWANENZANG_ID" "L"))
    (should (org-find-property "ZWANENZANG_ID" "N"))))

;; Region and find-done archiving loop over subtrees by calling
;; `org-archive-subtree' again, so each subtree is checked by itself.

(ert-deftest zwanenzang-archive-check-runs-per-subtree-in-a-region ()
  (zwanenzang-test--with-archive-scope '(("K" . "agnt"))
    (let ((org-loop-over-headlines-in-active-region 'start-level)
          (transient-mark-mode t))
      (zwanenzang-test--archive-goto "Parent")
      (set-mark (point))
      (zwanenzang-test--archive-goto "Personal")
      (activate-mark)
      (let ((before (buffer-string)))
        (should-error (org-archive-subtree) :type 'user-error)
        (should (equal before (buffer-string))))
      (should-not (zwanenzang-test--archive-file))
      (should (equal synced '("Project"))))))

(ert-deftest zwanenzang-archive-region-syncs-each-scope-once ()
  ;; Two subtrees of one scope and one outside any: one sync.
  (zwanenzang-test--with-archive-scope '(("O" . "done") ("L" . "agnt"))
    (zwanenzang-test--archive-goto "Draft")
    (org-todo "DONE")
    (let ((org-loop-over-headlines-in-active-region 'start-level)
          (transient-mark-mode t))
      (zwanenzang-test--archive-goto "Grouping")
      (set-mark (point))
      (goto-char (point-max))
      (activate-mark)
      (org-archive-subtree))
    (should (equal synced '("Project")))
    (dolist (id '("O" "L"))
      (should-not (org-find-property "ZWANENZANG_ID" id)))
    (goto-char (point-min))
    (should-not (re-search-forward "Chore" nil t))))

(ert-deftest zwanenzang-archive-check-runs-for-find-done ()
  ;; At the scope root, C-u offers each child without open TODO items.
  ;; The root itself, with Kid open below, is not checked.
  (zwanenzang-test--with-archive-scope '(("K" . "agnt") ("L" . "done"))
    (zwanenzang-test--archive-goto "Leaf")
    (org-todo "DONE")
    (zwanenzang-test--archive-goto "Project")
    (let (checked)
      (cl-letf (((symbol-function 'zwanenzang--archive-refuse-open)
                 (let ((real (symbol-function 'zwanenzang--archive-refuse-open)))
                   (lambda ()
                     (push (org-get-heading t t t t) checked)
                     (funcall real))))
                ((symbol-function 'y-or-n-p) #'always))
        (org-archive-subtree '(4)))
      (should (equal checked '("Leaf")))
      (should (equal synced '("Project")))
      (should-not (org-find-property "ZWANENZANG_ID" "L"))
      (should (org-find-property "ZWANENZANG_ID" "K")))))

(provide 'zwanenzang-archive-test)
;;; zwanenzang-archive-test.el ends here
