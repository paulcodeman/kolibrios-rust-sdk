// The current i686 runtime and libm fixture use x87. Do not query or modify
// XMM control state until the guest's SSE context support is verified.
__attribute__((visibility("hidden"))) unsigned long __hwcap=0;
