# The update sample for a computer: the sender, the command that makes keys and releases, and the tests. The board's program is in esp-idf/. Out of tree only; nothing is downloaded:
#   cmake -S . -B BUILD -DTPP_RUNTIME_CPP=<runtime-cpp> -DTPP_NANOPB_DIR=<nanopb 0.4> -DTPP_IDF_PATH=<ESP-IDF 6.1, for its Mbed TLS 4>
#   cmake --build BUILD && ctest --test-dir BUILD --output-on-failure        (add -DTPP_SANITIZE=ON for AddressSanitizer and UndefinedBehaviorSanitizer)
cmake_minimum_required(VERSION 3.20)
project(otalight LANGUAGES C CXX)

set(TPP_RUNTIME_CPP "" CACHE PATH "The runtime-cpp checkout that holds link/, firmware/ and updates/")
set(TPP_NANOPB_DIR "" CACHE PATH "The nanopb 0.4 folder with pb.h and pb_encode.c")
option(TPP_SANITIZE "Build everything with AddressSanitizer and UndefinedBehaviorSanitizer" OFF)
if(NOT EXISTS "${TPP_RUNTIME_CPP}/updates/CMakeLists.txt" OR NOT EXISTS "${TPP_NANOPB_DIR}/pb_encode.c")
  message(FATAL_ERROR "ota: set -DTPP_RUNTIME_CPP=<folder with updates/> and -DTPP_NANOPB_DIR=<nanopb 0.4 folder> (README.md)")
endif()
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)
set(CMAKE_C_EXTENSIONS OFF)
if(TPP_SANITIZE)
  add_compile_options(-fsanitize=address,undefined -fno-sanitize-recover=all -fno-omit-frame-pointer)
  add_link_options(-fsanitize=address,undefined)
endif()

set(TPP_BUILD_TESTS OFF CACHE BOOL "" FORCE)      # those of runtime-cpp
set(TPP_UPDATES_SERVICE ON CACHE BOOL "" FORCE)   # the host of the updates library
add_subdirectory("${TPP_RUNTIME_CPP}/firmware" firmware)
add_subdirectory("${TPP_RUNTIME_CPP}/updates" updates)
if(NOT TARGET tpp::updates_host)
  message(FATAL_ERROR "ota: runtime-cpp built no host of the updates")
endif()
add_library(ota_warnings INTERFACE)
target_compile_options(ota_warnings INTERFACE -Wall -Wextra -Wpedantic -Wconversion -Wshadow -Werror)

# The parts that know no application (README.md, "What you can take with you").
add_subdirectory(crypto)
add_subdirectory(release)
add_subdirectory(sender)

# The light: the real application and the real update service, for the tests.
add_library(otalight_app STATIC gen/nanopb/otalight/v1/otalight.pb.c update/calls.cpp update/device.cpp update/replay.cpp update/upload.cpp)
target_include_directories(otalight_app PUBLIC app update gen/firmware gen/link gen/nanopb "${TPP_RUNTIME_CPP}")
target_compile_options(otalight_app PUBLIC $<$<COMPILE_LANGUAGE:CXX>:-fno-exceptions -fno-rtti>)
target_link_libraries(otalight_app PUBLIC tpp_updates_payloads tpp::updates tpp::firmware tpp::link_cpp PRIVATE ota_warnings)

enable_testing()
include(test/tests.cmake)
