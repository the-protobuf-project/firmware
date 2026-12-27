cmake_minimum_required(VERSION 3.16)
# Bench for the ESP32-S3 with ESP-IDF: the same app/app.hpp as the computer's build (../CMakeLists.txt). It compiles and links; it has never run on a board.
# The paths are yours (a -D variable or the environment variable of the same name); nothing is downloaded:
#   TPP_RUNTIME_CPP  the runtime-cpp checkout (link/ and firmware/)      TPP_NANOPB_DIR  the nanopb 0.4 folder (pb.h, pb_encode.c)
#   idf.py -DTPP_RUNTIME_CPP=... -DTPP_NANOPB_DIR=... set-target esp32s3 build        or, with the check of gen/ first: fw build --project ..
foreach(var TPP_RUNTIME_CPP TPP_NANOPB_DIR)
  if(NOT ${var} AND DEFINED ENV{${var}})
    set(${var} "$ENV{${var}}")
  endif()
endforeach()
if(NOT EXISTS "${TPP_RUNTIME_CPP}/firmware/device/src/device_service.cpp")
  message(FATAL_ERROR "bench: set TPP_RUNTIME_CPP to the runtime-cpp checkout (it holds link/ and firmware/); now '${TPP_RUNTIME_CPP}'")
endif()
if(NOT EXISTS "${TPP_NANOPB_DIR}/pb_encode.c")
  message(FATAL_ERROR "bench: set TPP_NANOPB_DIR to a nanopb 0.4 folder (it holds pb.h and pb_encode.c); now '${TPP_NANOPB_DIR}'")
endif()
set(ENV{TPP_NANOPB_DIR} "${TPP_NANOPB_DIR}") # the component of Link's adapter reads the variable, also when ESP-IDF scans the components before project()
set(ENV{TPP_RUNTIME_CPP} "${TPP_RUNTIME_CPP}") # main/ reads it, for the sources of the standard service
list(APPEND EXTRA_COMPONENT_DIRS "${TPP_RUNTIME_CPP}/link/platforms/boards/esp32s3/tpp_link" "${TPP_RUNTIME_CPP}/firmware/boards/esp32s3/tpp_firmware"
     "${TPP_RUNTIME_CPP}/link/adapters/nanopb")
include($ENV{IDF_PATH}/tools/cmake/project.cmake)
project(bench)
