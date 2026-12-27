# The application component: the entry of the build (gen/firmware/blink.app_main.cpp), the owner's app/app.c, the generated base and Link's generated code, and the messages
# that nanopb wrote. REQUIRES: Link's component of the board (tpp_link), the device library (tpp_firmware) and nanopb (the component of Link's adapter).
set(blink_root "${CMAKE_CURRENT_LIST_DIR}/../..")
set(blink_entry "${blink_root}/gen/firmware/blink.app_main.cpp")
set(blink_owner "${blink_root}/app/app.c")
set(blink_messages "${blink_root}/gen/nanopb/blink/v1/blink.pb.c") # written by nanopb's generator, held to the warnings like our own files
idf_component_register(SRCS "${blink_entry}" "${blink_owner}" "${blink_messages}"
                       INCLUDE_DIRS "${blink_root}/gen/firmware" "${blink_root}/gen/link" "${blink_root}/gen/nanopb"
                       REQUIRES tpp_link tpp_firmware nanopb)
# The warnings of the repository, as errors, on our files only.
set_source_files_properties("${blink_entry}" PROPERTIES COMPILE_OPTIONS "-Wall;-Wextra;-Wpedantic;-Wconversion;-Wshadow;-Werror;-fno-exceptions;-fno-rtti")
set_source_files_properties("${blink_owner}" "${blink_messages}" PROPERTIES COMPILE_OPTIONS "-std=c11;-Wall;-Wextra;-Wpedantic;-Wconversion;-Wshadow;-Werror")
