use crate::SheetApp;

impl SheetApp {
    /// Keep the existing Help command available without contacting a release service.
    pub fn check_for_updates(&mut self) {
        self.message = Some((
            crate::channel::name().into(),
            "Update checks are disabled in this build.".into(),
        ));
    }
}
