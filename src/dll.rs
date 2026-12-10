use crate::allocation;
use core::ffi::CStr;
use kolibrios_abi::Object;

mod console;
pub use console::Console;

pub struct DLL {
    object: Object,
}

impl DLL {
    pub fn load_dll(name: &CStr) -> Result<Self, &'static str> {
        allocation::init();
        let object = unsafe { Object::load(name)? };
        Ok(Self { object })
    }

    pub fn get_func(&self, name: &CStr) -> Result<*const (), &'static str> {
        self.object.get_func(name)
    }
}
