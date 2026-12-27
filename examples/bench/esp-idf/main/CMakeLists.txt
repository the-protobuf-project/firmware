# The application component: the entry of the build (gen/firmware/bench.app_main.cpp), the owner's app/, the generated base, Link's generated code, the messages that nanopb
# wrote, and the standard device service: its sources are the device library's, compiled here against this project's messages and table.
include("${CMAKE_CURRENT_LIST_DIR}/../../cmake/messages.cmake")
set(bench_device "$ENV{TPP_RUNTIME_CPP}/firmware/device")
set(bench_cpp "${bench_root}/gen/firmware/bench.app_main.cpp")
foreach(bench_name device_commands device_events device_pins device_service device_settings)
  list(APPEND bench_cpp "${bench_device}/src/${bench_name}.cpp")
endforeach()
idf_component_register(SRCS ${bench_cpp} ${bench_messages}
                       INCLUDE_DIRS "${bench_root}/app" "${bench_root}/gen/firmware" "${bench_root}/gen/link" "${bench_root}/gen/nanopb" "${bench_device}/include"
                       REQUIRES tpp_link tpp_firmware nanopb)
# The warnings of the repository, as errors, on our files only.
set_source_files_properties(${bench_cpp} PROPERTIES COMPILE_OPTIONS "-Wall;-Wextra;-Wpedantic;-Wconversion;-Wshadow;-Werror;-fno-exceptions;-fno-rtti")
set_source_files_properties(${bench_messages} PROPERTIES COMPILE_OPTIONS "-std=c11;-Wall;-Wextra;-Wpedantic;-Wconversion;-Wshadow;-Werror")
