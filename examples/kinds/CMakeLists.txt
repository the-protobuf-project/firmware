# Kinds: the generated command-line client against a device with every kind of call. For a computer only; the paths are yours:
#   cmake -S . -B BUILD -DTPP_RUNTIME_CPP=<runtime-cpp checkout> -DTPP_NANOPB_DIR=<nanopb 0.4 folder>
#   cmake --build BUILD && ctest --test-dir BUILD --output-on-failure        (add -DTPP_SANITIZE=ON for AddressSanitizer and UndefinedBehaviorSanitizer)
cmake_minimum_required(VERSION 3.20)
project(kinds LANGUAGES C CXX)

set(TPP_RUNTIME_CPP "" CACHE PATH "The runtime-cpp checkout that holds link/ and firmware/ (never downloaded)")
set(TPP_NANOPB_DIR "" CACHE PATH "The nanopb 0.4 folder with pb.h and pb_encode.c (never downloaded)")
option(TPP_SANITIZE "Build everything with AddressSanitizer and UndefinedBehaviorSanitizer" OFF)
if(NOT EXISTS "${TPP_RUNTIME_CPP}/firmware/CMakeLists.txt" OR NOT EXISTS "${TPP_NANOPB_DIR}/pb_encode.c")
  message(FATAL_ERROR "kinds: set -DTPP_RUNTIME_CPP=<runtime-cpp> and -DTPP_NANOPB_DIR=<nanopb 0.4> (see README.md); now '${TPP_RUNTIME_CPP}' and '${TPP_NANOPB_DIR}'")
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

# Link and the device library, built here without their own tests. Link finds nanopb from TPP_NANOPB_DIR (its adapter: tpp::link_nanopb).
set(TPP_BUILD_TESTS OFF CACHE BOOL "" FORCE)
add_subdirectory("${TPP_RUNTIME_CPP}/firmware" firmware)

# Our files: the warnings of Link, as errors.
add_library(kinds_warnings INTERFACE)
target_compile_options(kinds_warnings INTERFACE -Wall -Wextra -Wpedantic -Wconversion -Wshadow -Werror)

# The messages, as nanopb's generator wrote them (gen/nanopb).
add_library(kinds_messages STATIC gen/nanopb/kinds/v1/kinds.pb.c)
target_include_directories(kinds_messages PUBLIC gen/nanopb)
target_link_libraries(kinds_messages PUBLIC tpp::link_nanopb PRIVATE kinds_warnings)

# The generated client.
add_executable(kinds_ctl gen/host/kinds.ctl.cpp)
target_include_directories(kinds_ctl PRIVATE gen/firmware gen/link gen/test)
target_link_libraries(kinds_ctl PRIVATE kinds_messages tpp::firmware_ctl kinds_warnings)

# The device of the test, by hand on Link.
add_executable(kinds_device test/device.cpp)
target_include_directories(kinds_device PRIVATE gen/firmware gen/link "${TPP_RUNTIME_CPP}")
target_link_libraries(kinds_device PRIVATE kinds_messages tpp::firmware tpp_link_serial kinds_warnings)

enable_testing()
add_executable(pty_wire ../blink/test/pty_wire.c)
target_compile_options(pty_wire PRIVATE -Wall -Wextra -Wpedantic -Werror)
add_test(NAME kinds_e2e COMMAND sh "${CMAKE_CURRENT_SOURCE_DIR}/test/e2e.sh" $<TARGET_FILE:kinds_device> $<TARGET_FILE:kinds_ctl> $<TARGET_FILE:pty_wire>)
set_tests_properties(kinds_e2e PROPERTIES TIMEOUT 120)

# The gateway (gateway: true in firmware.yaml) is a Rust program that `fw build --gateway` makes. Its test runs when it and grpcurl are there.
set(kinds_gateway "${CMAKE_CURRENT_SOURCE_DIR}/build/gateway/debug/kinds_gateway")
find_program(KINDS_GRPCURL grpcurl)
if(EXISTS "${kinds_gateway}" AND KINDS_GRPCURL)
  add_test(NAME kinds_gateway_e2e COMMAND sh "${CMAKE_CURRENT_SOURCE_DIR}/test/gateway_e2e.sh" $<TARGET_FILE:kinds_device> "${kinds_gateway}" $<TARGET_FILE:pty_wire> "${KINDS_GRPCURL}")
  set_tests_properties(kinds_gateway_e2e PROPERTIES TIMEOUT 120)
else()
  message(STATUS "kinds: no build/gateway (fw build --gateway) or no grpcurl, so the test of the gateway is not added")
endif()
