// Preserve the legacy SDK's public C ABI names and Rust signatures.
pub use kolibrios_abi::{
    define_button, define_window, display_message, end_window_draw, get_button_id,
    get_lang, load_dll, pressed_key, put_pixel, set_event_mask, start_window_draw,
    wait_event,
};

#[link(name = "syscalls")]
extern "C" {
    // Системный вызов для завершения программы
    #[link_name = "_exit"]
    pub fn exit() -> !;

    // Системный вызов для записи отладочной информации
    #[link_name = "_debug_write"]
    pub fn _debug_write(cl: u8);

    // Системные вызовы для управления кучей
    #[link_name = "_init_heap"]
    pub fn init_heap();

    #[link_name = "_alloc"]
    pub fn alloc(size: usize) -> *const u8;

    #[link_name = "_free"]
    pub fn free(block: *const u8) -> bool;

}
