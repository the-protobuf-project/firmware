cmake_minimum_required(VERSION 3.16)
# The OTA light for the ESP32-S3 with ESP-IDF 6.1: the same app/ and update/ as the tests on the computer. Nothing is downloaded. Needed, as -D or as an environment variable:
#   TPP_RUNTIME_CPP  the runtime-cpp checkout (link/, firmware/ and updates/)      TPP_NANOPB_DIR  the nanopb 0.4 folder
# Choices, each with -D:
#   OTA_PROGRAM    1, 2 or 3: the version to build (app/program.hpp)               OTA_BLUETOOTH   ON: Link over Bluetooth, for a phone. OFF: over the USB socket of the chip
#   OTA_KEYS       the C file with the public key, default ../update-key.pub.c     (made by "ota_release key", see ../README.md)
# Use a build folder for each choice: ../tools/build-image.sh does.
foreach(var TPP_RUNTIME_CPP TPP_NANOPB_DIR)
  if(NOT ${var} AND DEFINED ENV{${var}})
    set(${var} "$ENV{${var}}")
  endif()
endforeach()
get_filename_component(ota_root "${CMAKE_CURRENT_LIST_DIR}/.." ABSOLUTE)
set(OTA_PROGRAM 1 CACHE STRING "The version to build: 1, 2 or 3")
option(OTA_BLUETOOTH "Link over Bluetooth in place of USB" OFF)
set(OTA_KEYS "${ota_root}/update-key.pub.c" CACHE FILEPATH "The C file with the public key that the device trusts")
if(NOT EXISTS "${TPP_RUNTIME_CPP}/updates/adaptors/esp-idf/CMakeLists.txt" OR NOT EXISTS "${TPP_NANOPB_DIR}/pb_encode.c")
  message(FATAL_ERROR "ota: set TPP_RUNTIME_CPP to the runtime-cpp checkout with updates/, and TPP_NANOPB_DIR to a nanopb 0.4 folder")
endif()
if(NOT OTA_PROGRAM MATCHES "^[123]$")
  message(FATAL_ERROR "ota: OTA_PROGRAM is 1, 2 or 3, not '${OTA_PROGRAM}'")
endif()
if(NOT EXISTS "${OTA_KEYS}")
  message(FATAL_ERROR "ota: there is no key at ${OTA_KEYS}. Make one: ota_release key update-key.local update-key.pub.c (../README.md)")
endif()
execute_process(COMMAND sh "${TPP_RUNTIME_CPP}/updates/adaptors/check_keys.sh" "${OTA_KEYS}" RESULT_VARIABLE ota_bad)
if(ota_bad)
  message(FATAL_ERROR "ota: the key table was refused")
endif()

set(ENV{TPP_NANOPB_DIR} "${TPP_NANOPB_DIR}") # Link's adapter and components/tpp_updates read these when ESP-IDF scans the components
set(ENV{TPP_RUNTIME_CPP} "${TPP_RUNTIME_CPP}")
set(PROJECT_VER "${OTA_PROGRAM}.0.0")         # goes into the image; the device compares versions by it
set(ota_defaults "${CMAKE_CURRENT_LIST_DIR}/sdkconfig.defaults")
if(OTA_BLUETOOTH)
  list(APPEND ota_defaults "${CMAKE_CURRENT_LIST_DIR}/sdkconfig.bluetooth")
endif()
set(SDKCONFIG "${CMAKE_BINARY_DIR}/sdkconfig") # one for each build folder
set(SDKCONFIG_DEFAULTS "${ota_defaults}")
list(APPEND EXTRA_COMPONENT_DIRS "${TPP_RUNTIME_CPP}/link/platforms/boards/esp32s3/tpp_link" "${TPP_RUNTIME_CPP}/firmware/boards/esp32s3/tpp_firmware"
     "${TPP_RUNTIME_CPP}/link/adapters/nanopb") # and components/ of this folder, which ESP-IDF finds by itself
include($ENV{IDF_PATH}/tools/cmake/project.cmake)
project(otalight)

# Nothing in this sample may burn an eFuse: that cannot be undone. The check reads the settings that ESP-IDF made of the files above.
execute_process(COMMAND sh "${CMAKE_CURRENT_LIST_DIR}/check_settings.sh" "${SDKCONFIG}" "${CMAKE_CURRENT_LIST_DIR}/partitions.csv" RESULT_VARIABLE ota_bad)
if(ota_bad)
  message(FATAL_ERROR "ota: the settings were refused")
endif()
