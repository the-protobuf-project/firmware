cmake_minimum_required(VERSION 3.16)
# The build light for the ESP32-S3 with ESP-IDF: the same app/app.hpp as the computer's build (../CMakeLists.txt), over Link's component of the board, the device library's
# component and nanopb. The paths are yours (a -D variable or the environment variable of the same name); nothing is downloaded. "fw build --image" sets them.
#   TPP_RUNTIME_CPP  the runtime-cpp checkout (link/ and firmware/)      TPP_NANOPB_DIR  the nanopb 0.4 folder (pb.h, pb_encode.c)
foreach(var TPP_RUNTIME_CPP TPP_NANOPB_DIR)
  if(NOT ${var} AND DEFINED ENV{${var}})
    set(${var} "$ENV{${var}}")
  endif()
endforeach()
if(NOT TPP_RUNTIME_CPP OR NOT IS_DIRECTORY "${TPP_RUNTIME_CPP}/firmware")
  message(FATAL_ERROR "buildlight: set TPP_RUNTIME_CPP to the runtime-cpp checkout (it holds link/ and firmware/); now '${TPP_RUNTIME_CPP}'")
endif()
if(NOT TPP_NANOPB_DIR OR NOT EXISTS "${TPP_NANOPB_DIR}/pb_encode.c")
  message(FATAL_ERROR "buildlight: set TPP_NANOPB_DIR to a nanopb 0.4 folder (it holds pb.h and pb_encode.c); now '${TPP_NANOPB_DIR}'")
endif()
set(ENV{TPP_NANOPB_DIR} "${TPP_NANOPB_DIR}") # the component of Link's adapter reads the variable, also when ESP-IDF scans the components before project()
list(APPEND EXTRA_COMPONENT_DIRS "${TPP_RUNTIME_CPP}/link/platforms/boards/esp32s3/tpp_link" "${TPP_RUNTIME_CPP}/firmware/boards/esp32s3/tpp_firmware"
     "${TPP_RUNTIME_CPP}/link/adapters/nanopb")
include($ENV{IDF_PATH}/tools/cmake/project.cmake)
# TPP_FW_GEN: the folder with the generated files of this build, "gen" (firmware.yaml) or "gen-NAME" (firmware.NAME.yaml); fw build --wiring sets it.
if(NOT TPP_FW_GEN)
  set(TPP_FW_GEN gen)
endif()
include("${TPP_RUNTIME_CPP}/firmware/crypto/encryption.cmake") # does nothing unless the firmware file has "encryption:"
get_filename_component(buildlight_project "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)
tpp_fw_encryption("${buildlight_project}/${TPP_FW_GEN}" "${buildlight_project}")
project(buildlight)
