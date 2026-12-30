//! Folder-scoped `workspace.exec`: the command starts in the scope folder,
//! or in a `cwd` inside it. The command text is not rewritten.
use layerfs_api::Scope;
use layerfs_protocol::sdk::SdkValue;

fn t(s: &str) -> SdkValue {
    SdkValue::text(s)
}

fn map(args: &[(&str, SdkValue)]) -> SdkValue {
    SdkValue::Map(
        args.iter()
            .map(|(n, v)| ((*n).to_owned(), v.clone()))
            .collect(),
    )
}

fn scope(folder: &str) -> Scope {
    Scope::parse(&map(&[
        ("project", t("shop/api")),
        ("folder", t(folder)),
        ("branch", t("agent")),
    ]))
    .unwrap()
}

fn exec_args(cwd: Option<&str>, command: &str) -> SdkValue {
    let mut args = vec![("workspace", t("work:agent")), ("command", t(command))];
    if let Some(cwd) = cwd {
        args.push(("cwd", t(cwd)));
    }
    map(&args)
}

fn apply(folder: &str, cwd: Option<&str>, command: &str) -> SdkValue {
    let spec = layerfs_api::find("workspace.exec").unwrap();
    scope(folder)
        .apply(spec, exec_args(cwd, command))
        .unwrap_or_else(|e| panic!("apply {folder:?} cwd={cwd:?}: {e:?}"))
}

fn refuse(folder: &str, cwd: &str) -> (String, String) {
    let spec = layerfs_api::find("workspace.exec").unwrap();
    let err = scope(folder)
        .apply(spec, exec_args(Some(cwd), "pwd"))
        .unwrap_err();
    (err.code, err.message)
}

#[test]
fn scoped_exec_starts_in_the_folder_and_keeps_the_command() {
    let applied = apply("/web", None, "pwd");
    assert_eq!(applied.get_text("command"), Some("pwd"));
    assert_eq!(applied.get_text("cwd"), Some("/web"));
    assert_eq!(applied.get_text("in_project"), Some("shop/api"));
    assert_eq!(applied.get_text("namespace"), Some("agent"));

    let root = apply("/", None, "pwd");
    assert_eq!(root.get_text("command"), Some("pwd"));
    assert_eq!(root.get("cwd"), None);
}

#[test]
fn scoped_exec_keeps_a_cwd_inside_the_folder() {
    for (folder, cwd, start) in [
        ("/web", Some("/web"), "/web"),
        ("/web", Some("web"), "/web"),
        ("/web", Some("/web/"), "/web"),
        ("/web", Some("/web/src"), "/web/src"),
        ("/web", Some("web/src"), "/web/src"),
        ("/web", Some("/web/nested/deep"), "/web/nested/deep"),
        ("/a/b", None, "/a/b"),
        ("/a/b", Some("/a/b"), "/a/b"),
        ("/a/b", Some("/a/b/c"), "/a/b/c"),
        ("/a/b", Some("a/b/c"), "/a/b/c"),
        ("/", Some("/src"), "/src"),
        ("/", Some("src/app"), "/src/app"),
    ] {
        let applied = apply(folder, cwd, "pwd");
        assert_eq!(
            applied.get_text("command"),
            Some("pwd"),
            "folder={folder} cwd={cwd:?}"
        );
        match start {
            "/" => assert_eq!(applied.get("cwd"), None, "folder={folder} cwd={cwd:?}"),
            path => assert_eq!(
                applied.get_text("cwd"),
                Some(path),
                "folder={folder} cwd={cwd:?}"
            ),
        }
    }
}

#[test]
fn scoped_exec_refuses_cwd_outside_the_folder_or_with_traversal() {
    for (folder, cwd, message) in [
        ("/web", "/other", "out of scope: path"),
        ("/web", "/", "out of scope: path"),
        ("/web", "other", "out of scope: path"),
        ("/web", "nested", "out of scope: path"),
        ("/web", "/webby", "out of scope: path"),
        ("/a/b", "/a", "out of scope: path"),
        ("/a/b", "/a/bc", "out of scope: path"),
        (
            "/web",
            ".",
            "cwd is a folder of the Workspace as a path from its root, not \".\"",
        ),
        (
            "/web",
            "..",
            "cwd is a folder of the Workspace as a path from its root, not \"..\"",
        ),
        (
            "/web",
            "/web/../other",
            "cwd is a folder of the Workspace as a path from its root, not \"/web/../other\"",
        ),
        (
            "/web",
            "./src",
            "cwd is a folder of the Workspace as a path from its root, not \"./src\"",
        ),
        (
            "/web",
            "web/../src",
            "cwd is a folder of the Workspace as a path from its root, not \"web/../src\"",
        ),
    ] {
        let (code, got) = refuse(folder, cwd);
        assert_eq!(code, "InvalidInput", "folder={folder} cwd={cwd}");
        assert_eq!(got, message, "folder={folder} cwd={cwd}");
    }
}

#[test]
fn scoped_exec_leaves_shell_metacharacters_in_the_command() {
    let command = "pwd; echo 'quoted' && printf '%s\\n' \"$HOME\"";
    let applied = apply("/web", Some("/web/src"), command);
    assert_eq!(applied.get_text("command"), Some(command));
    assert_eq!(applied.get_text("cwd"), Some("/web/src"));

    let quoted_folder = apply("/web's", None, "true");
    assert_eq!(quoted_folder.get_text("command"), Some("true"));
    assert_eq!(quoted_folder.get_text("cwd"), Some("/web's"));
}
