cmake_minimum_required(VERSION 3.16)
# Blink in C for the ESP32-S3 with ESP-IDF: the same app/app.c as the computer's build (../CMakeLists.txt), over Link's component of the board, the device library's component and
# nanopb. It compiles and links; it has never run on a board. The paths are yours (a -D variable or the environment variable of the same name); nothing is downloaded:
#   TPP_RUNTIME_CPP  the runtime-cpp checkout (link/ and firmware/)      TPP_NANOPB_DIR  the nanopb 0.4 folder (pb.h, pb_encode.c)
#   TPP_WIRING       the wiring file of this project, default firmware.yaml, whose pin is "unknown" as committed: the configure step REFUSES it. To prove size and link
#                    use firmware.test-pin.yaml (pin 2: a TEST PIN, no board's LED). The wiring file must be the one that gen/ was made from (cmake/wiring.cmake checks it).
#   idf.py -DTPP_RUNTIME_CPP=... -DTPP_NANOPB_DIR=... -DTPP_WIRING=firmware.test-pin.yaml set-target esp32s3 build
foreach(var TPP_RUNTIME_CPP TPP_NANOPB_DIR TPP_WIRING)
  if(NOT ${var} AND DEFINED ENV{${var}})
    set(${var} "$ENV{${var}}")
  endif()
endforeach()
if(NOT TPP_WIRING)
  set(TPP_WIRING "firmware.yaml")
endif()
if(NOT TPP_RUNTIME_CPP OR NOT IS_DIRECTORY "${TPP_RUNTIME_CPP}/firmware")
  message(FATAL_ERROR "blink: set TPP_RUNTIME_CPP to the runtime-cpp checkout (it holds link/ and firmware/); now '${TPP_RUNTIME_CPP}'")
endif()
if(NOT TPP_NANOPB_DIR OR NOT EXISTS "${TPP_NANOPB_DIR}/pb_encode.c")
  message(FATAL_ERROR "blink: set TPP_NANOPB_DIR to a nanopb 0.4 folder (it holds pb.h and pb_encode.c); now '${TPP_NANOPB_DIR}'")
endif()
include("${CMAKE_CURRENT_LIST_DIR}/../cmake/wiring.cmake") # refuses a pin that is not a number, and a gen/ that was made for another pin
set(ENV{TPP_NANOPB_DIR} "${TPP_NANOPB_DIR}") # the component of Link's adapter reads the variable, also when ESP-IDF scans the components before project()
set(TPP_FIRMWARE_COMPONENT "${TPP_RUNTIME_CPP}/firmware/boards/esp32s3/tpp_firmware")
if(NOT EXISTS "${TPP_FIRMWARE_COMPONENT}/CMakeLists.txt")
  message(FATAL_ERROR "blink: the device library has no ESP-IDF component at ${TPP_FIRMWARE_COMPONENT}")
endif()
list(APPEND EXTRA_COMPONENT_DIRS "${TPP_RUNTIME_CPP}/link/platforms/boards/esp32s3/tpp_link" "${TPP_FIRMWARE_COMPONENT}" "${TPP_RUNTIME_CPP}/link/adapters/nanopb")
include($ENV{IDF_PATH}/tools/cmake/project.cmake)
project(blink_c)
