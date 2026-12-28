# The build light for a computer: the owner's App (app/app.hpp) on the simulated chip, the device program, and the tests. The same app source builds for the ESP32-S3
# with ESP-IDF (esp-idf/). Out of tree only; the paths are yours, none is written here:
#   cmake -S . -B BUILD -DTPP_RUNTIME_CPP=<runtime-cpp checkout> -DTPP_NANOPB_DIR=<nanopb 0.4 folder>
#   cmake --build BUILD && ctest --test-dir BUILD --output-on-failure        (add -DTPP_SANITIZE=ON for AddressSanitizer and UndefinedBehaviorSanitizer)
cmake_minimum_required(VERSION 3.20)
project(buildlight LANGUAGES C CXX)

set(TPP_RUNTIME_CPP "" CACHE PATH "The runtime-cpp checkout that holds link/ and firmware/ (never downloaded)")
set(TPP_NANOPB_DIR "" CACHE PATH "The nanopb 0.4 folder with pb.h and pb_encode.c (never downloaded)")
option(TPP_SANITIZE "Build everything with AddressSanitizer and UndefinedBehaviorSanitizer" OFF)
if(NOT EXISTS "${TPP_RUNTIME_CPP}/firmware/CMakeLists.txt" OR NOT EXISTS "${TPP_NANOPB_DIR}/pb_encode.c")
  message(FATAL_ERROR "buildlight: set -DTPP_RUNTIME_CPP=<runtime-cpp> and -DTPP_NANOPB_DIR=<nanopb 0.4> (see README.md); now '${TPP_RUNTIME_CPP}' and '${TPP_NANOPB_DIR}'")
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

# Encryption (Link's own protection): off, as in the builds that people use. ON also builds and tests the device of firmware.bluetooth-encrypted.yaml, with a throwaway key
# made in the build folder, and lets light_ctl take --key-file. It needs the Mbed TLS 4 that ESP-IDF 6.1 has: -DTPP_MBEDTLS4_DIR, or the variable TPP_IDF_PATH.
option(LIGHT_ENCRYPTION "Build and test the encrypted device, and light_ctl --key-file" OFF)
if(LIGHT_ENCRYPTION)
  set(TPP_LINK_SECURITY ON)
  set(buildlight_key "${CMAKE_BINARY_DIR}/test-key/link-key.local")
  set(TPP_FW_LINK_KEY_C "${CMAKE_BINARY_DIR}/test-key/link_key.c")
  if(NOT EXISTS "${buildlight_key}")
    string(RANDOM LENGTH 64 ALPHABET 0123456789abcdef buildlight_digits) # for the tests of this computer only: not fit for a device (use fw key new)
    file(WRITE "${buildlight_key}" "${buildlight_digits}\n")
  endif()
  include("${TPP_RUNTIME_CPP}/firmware/crypto/encryption.cmake")
  tpp_fw_link_key_source("${buildlight_key}" "${TPP_FW_LINK_KEY_C}" "${CMAKE_CURRENT_SOURCE_DIR}")
endif()

# Link and the device library, built here without their own tests. Link finds nanopb from TPP_NANOPB_DIR (its adapter: tpp::link_nanopb).
set(TPP_BUILD_TESTS OFF CACHE BOOL "" FORCE)
add_subdirectory("${TPP_RUNTIME_CPP}/firmware" firmware)

# Our files: the warnings of Link, as errors.
add_library(buildlight_warnings INTERFACE)
target_compile_options(buildlight_warnings INTERFACE -Wall -Wextra -Wpedantic -Wconversion -Wshadow -Werror)

# The messages, as nanopb's generator wrote them (gen/nanopb).
add_library(buildlight_messages STATIC gen/nanopb/buildlight/v1/buildlight.pb.c)
target_include_directories(buildlight_messages PUBLIC gen/nanopb)
target_link_libraries(buildlight_messages PUBLIC tpp::link_nanopb PRIVATE buildlight_warnings)

# The application of the build: the owner's app/, the generated base (gen/firmware), Link's generated code (gen/link), the library and the messages.
add_library(buildlight_app INTERFACE)
target_include_directories(buildlight_app INTERFACE app gen/firmware gen/link)
target_link_libraries(buildlight_app INTERFACE buildlight_messages tpp::firmware tpp::link_cpp)
target_compile_options(buildlight_app INTERFACE $<$<COMPILE_LANGUAGE:CXX>:-fno-exceptions -fno-rtti>)

# The device program for a computer: the app on the simulated chip over a serial line (gen/firmware/buildlight.main.cpp).
add_executable(buildlight_device gen/firmware/buildlight.main.cpp)
target_link_libraries(buildlight_device PRIVATE buildlight_app tpp::firmware_hw_sim tpp_link_serial buildlight_warnings)

# The program of the computer, generated from the proto: buildlight_ctl PORT report-build --phase RUNNING.
add_executable(buildlight_ctl gen/host/buildlight.ctl.cpp)
target_include_directories(buildlight_ctl PRIVATE gen/firmware gen/link gen/test)
target_link_libraries(buildlight_ctl PRIVATE buildlight_messages tpp::firmware_ctl buildlight_warnings)

# The same by hand, for the device with encryption: the generated program has no key.
if(LIGHT_ENCRYPTION)
  add_executable(light_ctl host/light_ctl.cpp)
  target_include_directories(light_ctl PRIVATE gen/test)
  target_link_libraries(light_ctl PRIVATE buildlight_app tpp_link_serial buildlight_warnings)
endif()

# The tests: the same app on the simulated chip, a host on the other end of Link's memory wire (test/). googletest when installed, else Link's stand-in.
enable_testing()
find_package(Threads REQUIRED)
find_package(GTest QUIET)
if(GTest_FOUND)
  set(buildlight_gtest GTest::gtest_main)
else()
  add_library(buildlight_minigtest STATIC "${TPP_RUNTIME_CPP}/link/tests/minigtest/gtest_main.cc")
  target_include_directories(buildlight_minigtest PUBLIC "${TPP_RUNTIME_CPP}/link/tests/minigtest")
  set(buildlight_gtest buildlight_minigtest)
endif()
add_executable(buildlight_test test/light_test.cpp test/color_test.cpp test/kept_color_test.cpp test/look_test.cpp test/bad_test.cpp test/life_test.cpp test/host.cpp)
target_include_directories(buildlight_test PRIVATE test gen/test "${TPP_RUNTIME_CPP}")
target_link_libraries(buildlight_test PRIVATE buildlight_app tpp::firmware_hw_sim tpp_link_memory ${buildlight_gtest} Threads::Threads buildlight_warnings)
add_test(NAME buildlight_test COMMAND buildlight_test)

# The end-to-end test: the real device program and the generated buildlight_ctl on two pseudo-terminals that pty_wire (the one of Blink) joins.
add_executable(pty_wire ../blink/test/pty_wire.c)
target_compile_options(pty_wire PRIVATE -Wall -Wextra -Wpedantic -Werror)
add_test(NAME buildlight_e2e COMMAND sh "${CMAKE_CURRENT_SOURCE_DIR}/test/e2e.sh" $<TARGET_FILE:buildlight_device> $<TARGET_FILE:buildlight_ctl> $<TARGET_FILE:pty_wire>)
set_tests_properties(buildlight_e2e PROPERTIES TIMEOUT 120)

# The encrypted device: the same app and tests' rig over the generated files of firmware.bluetooth-encrypted.yaml.
if(LIGHT_ENCRYPTION)
  add_library(buildlight_secure INTERFACE)
  target_include_directories(buildlight_secure INTERFACE app gen-bluetooth-encrypted/firmware gen/link)
  target_link_libraries(buildlight_secure INTERFACE buildlight_messages tpp::firmware tpp::link_cpp tpp::firmware_hw_sim buildlight_warnings)
  target_compile_options(buildlight_secure INTERFACE $<$<COMPILE_LANGUAGE:CXX>:-fno-exceptions -fno-rtti>)
  add_executable(buildlight_secure_device gen-bluetooth-encrypted/firmware/buildlight.main.cpp)
  target_link_libraries(buildlight_secure_device PRIVATE buildlight_secure tpp_link_serial)
  add_executable(buildlight_secure_test test/secure_test.cpp test/host.cpp)
  target_include_directories(buildlight_secure_test PRIVATE test gen/test "${TPP_RUNTIME_CPP}")
  target_link_libraries(buildlight_secure_test PRIVATE buildlight_secure tpp_link_memory ${buildlight_gtest} Threads::Threads)
  add_test(NAME buildlight_secure_test COMMAND buildlight_secure_test)
  add_test(NAME buildlight_secure_e2e COMMAND sh "${CMAKE_CURRENT_SOURCE_DIR}/test/secure_e2e.sh" $<TARGET_FILE:buildlight_secure_device> $<TARGET_FILE:buildlight_device>
           $<TARGET_FILE:light_ctl> $<TARGET_FILE:pty_wire> "${buildlight_key}")
  set_tests_properties(buildlight_secure_e2e PROPERTIES TIMEOUT 120)
endif()

# The bridge to a backend: gRPC on one side, Link on the other. Needs gRPC for C++, so it is off unless asked for.
option(LIGHT_GATEWAY "Build gateway/: light_gateway and its end-to-end test" OFF)
if(LIGHT_GATEWAY)
  add_subdirectory(gateway)
endif()
