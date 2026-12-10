ENTRY(_start)

PATH_SIZE   = 1024;
PARAMS_SIZE =  256;
STACK_SIZE  = 2*1024*1024;

SECTIONS {
  . = 0;
  hdr : {
    LONG(0x554e454D);
    LONG(0x31305445);
    LONG(1);                                               // Header version
    LONG(_start);                                        // Program start
    LONG(END);                                             // Image size
    LONG(STACK_TOP); // Required amount of memory
    LONG(STACK_TOP); // Stack
    LONG(__kos_params);                            // Boot params
    LONG(FILE_END);                                        // Application path
  }

  .text : {
    *(.text)
    *(.text.*)
  }

  .data : ALIGN(64) {
    *(.rodata .rodata.*)
    *(const)
    *(CONST)
    *(.data .data.*)
    *(.debug_gdb_scripts)
    *(data)
  }

  .init_array : ALIGN(4) {
    __kos_init_array_start = .;
    KEEP(*(SORT_BY_INIT_PRIORITY(.init_array.*)))
    KEEP(*(.init_array))
    __kos_init_array_end = .;
  }

  /* Image covers code and data; .bss follows it */
  .image_pad : { . = ALIGN(4); BYTE(0) }
  END = .;

  .bss : {*(.bss .bss.* COMMON)}

  FILE_END = .;
  __kos_params = FILE_END + PATH_SIZE;
  STACK_TOP = ALIGN(FILE_END + PATH_SIZE + PARAMS_SIZE + STACK_SIZE, 16);

  /DISCARD/ : { *(.eh_frame*) }
}


ASSERT(ADDR(hdr) == 0, "KEX header must start at zero")
