use crate::{allocation, sys};
use core::ffi::CStr;

mod console;
pub use console::Console;

#[repr(C)]
struct Export {
    name: *const core::ffi::c_char,
    address: *const (),
}

pub struct DLL {
    table: *const Export,
}

impl DLL {
    pub fn load_dll(name: &CStr) -> Result<Self, &'static str> {
        allocation::init();
        let table = unsafe { sys::load_dll(name.as_ptr().cast()) }.cast::<Export>();
        if table.is_null() {
            Err("Library load error")
        } else {
            Ok(Self { table })
        }
    }

    pub fn get_func(&self, name: &CStr) -> Result<*const (), &'static str> {
        // The OS returns a table of name/address pairs terminated by a null name.
        let mut row = self.table;
        loop {
            let item = unsafe { &*row };
            if item.name.is_null() {
                return Err("Function not found");
            }
            if unsafe { CStr::from_ptr(item.name) } == name {
                return (!item.address.is_null())
                    .then_some(item.address)
                    .ok_or("Function address is null");
            }
            row = unsafe { row.add(1) };
        }
    }
}
