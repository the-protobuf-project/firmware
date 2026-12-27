# Bench for a computer: the empty App (app/app.hpp) with the standard device service on the simulated chip, the device program, and the tests over Link's memory wire.
# Out of tree only; the paths are yours, none is written here:
#   cmake -S . -B BUILD -DTPP_RUNTIME_CPP=<runtime-cpp checkout> -DTPP_NANOPB_DIR=<nanopb 0.4 folder>
#   cmake --build BUILD && ctest --test-dir BUILD --output-on-failure        (add -DTPP_SANITIZE=ON for AddressSanitizer and UndefinedBehaviorSanitizer)
# gen/ is made from firmware.yaml: after a change of it run "fw generate --project ." ("fw generate --check" says whether it is current).
cmake_minimum_required(VERSION 3.20)
project(bench LANGUAGES C CXX)

set(TPP_RUNTIME_CPP "" CACHE PATH "The runtime-cpp checkout that holds link/ and firmware/ (never downloaded)")
set(TPP_NANOPB_DIR "" CACHE PATH "The nanopb 0.4 folder with pb.h and pb_encode.c (never downloaded)")
option(TPP_SANITIZE "Build everything with AddressSanitizer and UndefinedBehaviorSanitizer" OFF)
if(NOT EXISTS "${TPP_RUNTIME_CPP}/firmware/CMakeLists.txt")
  message(FATAL_ERROR "bench: set -DTPP_RUNTIME_CPP=<runtime-cpp checkout>; now '${TPP_RUNTIME_CPP}'")
endif()
if(NOT EXISTS "${TPP_NANOPB_DIR}/pb_encode.c")
  message(FATAL_ERROR "bench: set -DTPP_NANOPB_DIR=<nanopb 0.4 folder with pb_encode.c>; now '${TPP_NANOPB_DIR}'")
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
if(NOT TARGET tpp::link_nanopb)
  message(FATAL_ERROR "bench: Link built no nanopb adapter from TPP_NANOPB_DIR")
endif()

# Our files: the warnings of Link, as errors.
add_library(bench_warnings INTERFACE)
target_compile_options(bench_warnings INTERFACE -Wall -Wextra -Wpedantic -Wconversion -Wshadow -Werror)

# The messages of the standard service, as nanopb's generator wrote them.
include("${CMAKE_CURRENT_LIST_DIR}/cmake/messages.cmake")
add_library(bench_messages STATIC ${bench_messages})
target_include_directories(bench_messages PUBLIC gen/nanopb)
target_link_libraries(bench_messages PUBLIC tpp::link_nanopb PRIVATE bench_warnings)

# The application: the owner's app/, the generated base (gen/firmware), Link's generated code (gen/link), and the standard service, which the library gives as sources
# (tpp::firmware_device) because it is compiled against this project's messages and table.
add_library(bench_app STATIC)
target_include_directories(bench_app PUBLIC app gen/firmware gen/link)
target_link_libraries(bench_app PUBLIC bench_messages tpp::firmware tpp::link_cpp PRIVATE tpp::firmware_device bench_warnings)
target_include_directories(bench_app PUBLIC "$<TARGET_PROPERTY:tpp::firmware_device,INTERFACE_INCLUDE_DIRECTORIES>")
target_compile_options(bench_app PUBLIC $<$<COMPILE_LANGUAGE:CXX>:-fno-exceptions -fno-rtti>)

# The device program for a computer: the app on the simulated chip over a serial line (gen/firmware/bench.main.cpp).
add_executable(bench_device gen/firmware/bench.main.cpp)
target_link_libraries(bench_device PRIVATE bench_app tpp::firmware_hw_sim tpp_link_serial bench_warnings)

# The tests: the same app on the simulated chip, a host on the other end of Link's memory wire (test/). googletest when installed, else Link's stand-in.
enable_testing()
find_package(Threads REQUIRED)
find_package(GTest QUIET)
if(GTest_FOUND)
  set(bench_gtest GTest::gtest_main)
else()
  add_library(bench_minigtest STATIC "${TPP_RUNTIME_CPP}/link/tests/minigtest/gtest_main.cc")
  target_include_directories(bench_minigtest PUBLIC "${TPP_RUNTIME_CPP}/link/tests/minigtest")
  set(bench_gtest bench_minigtest)
endif()
add_executable(bench_test test/read_test.cpp test/pin_test.cpp test/refuse_test.cpp test/batch_test.cpp test/event_test.cpp test/life_test.cpp test/claim_test.cpp test/claim_safe_test.cpp test/drop_test.cpp test/size_test.cpp test/analog_test.cpp test/settings_test.cpp test/settings_life_test.cpp test/settings_limit_test.cpp test/settings_fault_test.cpp test/settings_owner_test.cpp test/owner_state_test.cpp test/host.cpp)
target_include_directories(bench_test PRIVATE test gen/test "${TPP_RUNTIME_CPP}")
target_link_libraries(bench_test PRIVATE bench_app tpp::firmware_hw_sim tpp_link_memory ${bench_gtest} Threads::Threads bench_warnings)
add_test(NAME bench_test COMMAND bench_test)
