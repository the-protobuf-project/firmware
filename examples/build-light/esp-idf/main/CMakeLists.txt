# The application component: the entry of the build (gen/firmware/buildlight.app_main.cpp), the owner's app/, the generated base and Link's generated code, and the messages
# that nanopb wrote. REQUIRES: Link's component of the board (tpp_link), the device library (tpp_firmware) and nanopb (the component of Link's adapter).
set(buildlight_root "${CMAKE_CURRENT_LIST_DIR}/../..")
# TPP_FW_GEN: the folder with the entry of this build, "gen" (firmware.yaml) or "gen-bluetooth" (firmware.bluetooth.yaml); fw build --wiring sets it.
if(NOT TPP_FW_GEN)
  set(TPP_FW_GEN gen)
endif()
set(buildlight_entry "${buildlight_root}/${TPP_FW_GEN}/firmware/buildlight.app_main.cpp")
set(buildlight_messages "${buildlight_root}/gen/nanopb/buildlight/v1/buildlight.pb.c") # written by nanopb's generator, held to the warnings like our own files
idf_component_register(SRCS "${buildlight_entry}" "${buildlight_messages}"
                       INCLUDE_DIRS "${buildlight_root}/app" "${buildlight_root}/${TPP_FW_GEN}/firmware" "${buildlight_root}/gen/link" "${buildlight_root}/gen/nanopb"
                       REQUIRES tpp_link tpp_firmware nanopb)
# The warnings of the repository, as errors, on our files only.
set_source_files_properties("${buildlight_entry}" PROPERTIES COMPILE_OPTIONS "-Wall;-Wextra;-Wpedantic;-Wconversion;-Wshadow;-Werror;-fno-exceptions;-fno-rtti")
set_source_files_properties("${buildlight_messages}" PROPERTIES COMPILE_OPTIONS "-std=c11;-Wall;-Wextra;-Wpedantic;-Wconversion;-Wshadow;-Werror")
