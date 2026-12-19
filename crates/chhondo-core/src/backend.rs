use crate::model::*;

pub trait DesktopBackend: Send + Sync {
    fn capabilities(&self) -> Capabilities;
    fn list_desktops(&self) -> Result<Vec<Desktop>, BackendError>;
    fn list_windows(&self) -> Result<Vec<WindowInfo>, BackendError>;
    fn switch(&self, id: &DesktopId) -> Result<(), BackendError>;
    fn create(&self) -> Result<DesktopId, BackendError>;
    fn remove(&self, id: &DesktopId) -> Result<(), BackendError>;
    fn move_window(&self, w: WindowId, to: &DesktopId) -> Result<(), BackendError>;
    /// Native name set on the OS desktop, if the OS supports names.
    fn rename(&self, _id: &DesktopId, _name: &str) -> Result<(), BackendError> {
        Err(BackendError::Unsupported("Renaming in the OS"))
    }
    fn can_reorder(&self) -> bool {
        false
    }
    fn move_desktop(&self, _id: &DesktopId, _index: usize) -> Result<(), BackendError> {
        Err(BackendError::Unsupported("Rearranging desktops"))
    }
    fn subscribe(&self, f: Box<dyn Fn(DesktopEvent) + Send + Sync>);
}
