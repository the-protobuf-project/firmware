# The update core of runtime-cpp and its adaptor for ESP-IDF, as a component. runtime-cpp has one of its own (updates/adaptors/esp-idf/CMakeLists.txt), but ESP-IDF 6.1 cannot read
# it: it uses CONFIGURE_DEPENDS, which CMake refuses in the first read of the components. When that is repaired there, this folder can go.
if(NOT TPP_RUNTIME_CPP)
  set(TPP_RUNTIME_CPP "$ENV{TPP_RUNTIME_CPP}") # the first read sees the environment only
endif()
set(updates "${TPP_RUNTIME_CPP}/updates")
file(GLOB core "${updates}/src/*.c")
set(adaptor "${updates}/adaptors/esp-idf")
idf_component_register(SRCS ${core} "${adaptor}/boot.c" "${adaptor}/slot.c" "${adaptor}/store.c" "${adaptor}/misc.c"
                       INCLUDE_DIRS "${updates}/include" "${adaptor}"
                       PRIV_INCLUDE_DIRS "${updates}/src"
                       REQUIRES app_update nvs_flash esp_partition esp_timer mbedtls
                       PRIV_REQUIRES esp_system bootloader_support esp_app_format)
