use pm::root::root_dir;
use std::env;

// One test only: it changes this process's environment and current directory.
#[test]
fn f_0002_3_root_is_pm_root_dir_or_current_directory() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = tempfile::tempdir().unwrap();
    env::set_current_dir(cwd.path()).unwrap();

    // SAFETY: this test binary runs no other test, so no other thread reads the environment.
    unsafe { env::set_var("PM_ROOT_DIR", dir.path()) };
    assert_eq!(root_dir(), dir.path());

    unsafe { env::remove_var("PM_ROOT_DIR") };
    assert_eq!(root_dir(), env::current_dir().unwrap());

    unsafe { env::set_var("PM_ROOT_DIR", "") };
    assert_eq!(root_dir(), env::current_dir().unwrap());
}
