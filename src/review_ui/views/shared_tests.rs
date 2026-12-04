use super::*;

#[test]
fn update_dialog_wires_full_release_notes_link_to_release_url() {
    assert!(render_update_dialog_html().contains("id='updateReleaseDocLink'"));
    assert!(UPDATE_CLIENT_JS.contains("document.getElementById('updateReleaseDocLink')"));
    assert!(UPDATE_CLIENT_JS.contains("data.release_url"));
}
