//! Reading a corpus from a Git commit.

#[cfg(test)]
mod git_corpus {
    use std::path::Path;
    use std::process::Command;

    use mif_retrieval_eval::{Corpus, EvalError};

    fn git(repo: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
            ])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .arg("-C")
            .arg(repo)
            .args(args)
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?}");
    }

    #[test]
    fn reads_the_commit_and_not_the_working_tree() {
        let repo = Path::new(env!("CARGO_TARGET_TMPDIR")).join("git-corpus");
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(repo.join(".hidden")).unwrap();
        let doc = "---\nid: a1a1a1a1-0000-4000-8000-000000000001\ntype: semantic\ntitle: Committed\n---\n\nText.\n";
        std::fs::write(repo.join("caf\u{e9} one.md"), doc).unwrap();
        std::fs::write(repo.join(".hidden/x.md"), doc).unwrap();
        git(&repo, &["init", "-q"]);
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "one"]);
        std::fs::write(
            repo.join("caf\u{e9} one.md"),
            doc.replace("Committed", "Edited"),
        )
        .unwrap();

        let corpus = Corpus::from_git(&repo, "HEAD").unwrap();
        assert_eq!(corpus.docs().len(), 1);
        assert_eq!(corpus.docs()[0].path, "caf\u{e9} one.md");
        assert_eq!(corpus.docs()[0].title, "Committed");
        assert!(matches!(
            Corpus::from_git(&repo, "no-such-commit"),
            Err(EvalError::Git { .. })
        ));
    }
}
