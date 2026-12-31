//! A demonstration for T4, never merged: who runs this.

#[test]
#[ignore = "needs root"]
fn runs_as_root() {
    let id = std::process::Command::new("id").arg("-u").output().unwrap();
    assert_eq!(id.stdout, b"0\n");
}
