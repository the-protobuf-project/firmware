# The program: the entry, the owner's app/, the update service, the cryptography, the public key and the messages.
get_filename_component(ota_root "${CMAKE_CURRENT_LIST_DIR}/../.." ABSOLUTE)
file(GLOB_RECURSE ota_messages "${ota_root}/gen/nanopb/*.pb.c") # written by nanopb's generator
set(ota_service "${ota_root}/update/calls.cpp" "${ota_root}/update/device.cpp" "${ota_root}/update/replay.cpp" "${ota_root}/update/upload.cpp")
set(ota_c "${ota_root}/crypto/ota_crypto.c")
if(NOT CMAKE_SCRIPT_MODE_FILE) # the first read of ESP-IDF does not know the choice
  list(APPEND ota_c "${OTA_KEYS}")
endif()
idf_component_register(SRCS main.cpp ${ota_service} ${ota_c} ${ota_messages}
                       INCLUDE_DIRS "${ota_root}/app" "${ota_root}/update" "${ota_root}/crypto" "${ota_root}/gen/firmware" "${ota_root}/gen/link" "${ota_root}/gen/nanopb"
                       REQUIRES tpp_link tpp_firmware nanopb tpp_updates app_update nvs_flash mbedtls)
if(NOT CMAKE_SCRIPT_MODE_FILE)
  target_compile_definitions(${COMPONENT_LIB} PRIVATE "OTA_PROGRAM=${OTA_PROGRAM}")
endif()
# The warnings of the repository, as errors, on our files only. main.cpp reaches headers of ESP-IDF, which are not clean under -Wpedantic and -Wconversion.
set_source_files_properties(main.cpp PROPERTIES COMPILE_OPTIONS "-Wall;-Wextra;-Wshadow;-Werror;-fno-exceptions;-fno-rtti")
set_source_files_properties(${ota_service} PROPERTIES COMPILE_OPTIONS "-Wall;-Wextra;-Wpedantic;-Wconversion;-Wshadow;-Werror;-fno-exceptions;-fno-rtti")
set_source_files_properties(${ota_c} PROPERTIES COMPILE_OPTIONS "-Wall;-Wextra;-Wconversion;-Wshadow;-Werror")
set_source_files_properties(${ota_messages} PROPERTIES COMPILE_OPTIONS "-std=c11;-Wall;-Wextra;-Wpedantic;-Wconversion;-Wshadow;-Werror")
