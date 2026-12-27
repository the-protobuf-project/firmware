# Blink in C for a computer: the owner's app/app.c on the simulated chip, the device program, and the tests of ../blink over Link's memory wire: the same test
# program as the C++ app has. The same app source builds for the ESP32-S3 with ESP-IDF (esp-idf/). Out of tree only; the paths are yours, none is written here:
#   cmake -S . -B BUILD -DTPP_RUNTIME_CPP=<runtime-cpp checkout> -DTPP_NANOPB_DIR=<nanopb 0.4 folder> -DTPP_WIRING=firmware.test-pin.yaml
#   cmake --build BUILD && ctest --test-dir BUILD --output-on-failure        (add -DTPP_SANITIZE=ON for AddressSanitizer and UndefinedBehaviorSanitizer)
# Without -DTPP_WIRING the file is firmware.yaml, whose pin is "unknown" as committed: the configure step REFUSES it, as "fw check" does.
cmake_minimum_required(VERSION 3.20)
project(blink_c LANGUAGES C CXX)

set(TPP_RUNTIME_CPP "" CACHE PATH "The runtime-cpp checkout that holds link/ and firmware/ (never downloaded)")
set(TPP_NANOPB_DIR "" CACHE PATH "The nanopb 0.4 folder with pb.h and pb_encode.c (never downloaded)")
set(TPP_WIRING "firmware.yaml" CACHE STRING "The wiring file of this build, relative to this folder: firmware.yaml, or firmware.test-pin.yaml to prove size and link")
option(TPP_SANITIZE "Build everything with AddressSanitizer and UndefinedBehaviorSanitizer" OFF)
foreach(var TPP_RUNTIME_CPP TPP_NANOPB_DIR)
  if(NOT ${var} OR NOT IS_DIRECTORY "${${var}}")
    message(FATAL_ERROR "blink: set -D${var}=<folder> (see README.md); now '${${var}}'")
  endif()
endforeach()
if(NOT EXISTS "${TPP_NANOPB_DIR}/pb_encode.c")
  message(FATAL_ERROR "blink: TPP_NANOPB_DIR has no pb_encode.c: it must be the folder of a nanopb 0.4 checkout")
endif()
include("${CMAKE_CURRENT_LIST_DIR}/cmake/wiring.cmake") # refuses a pin that is not a number, and a gen/ that was made for another pin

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
  message(FATAL_ERROR "blink: Link built no nanopb adapter from TPP_NANOPB_DIR")
endif()

# Our files: the warnings of Link, as errors.
add_library(blink_warnings INTERFACE)
target_compile_options(blink_warnings INTERFACE -Wall -Wextra -Wpedantic -Wconversion -Wshadow -Werror)

# The messages, as nanopb's generator wrote them (gen/nanopb).
add_library(blink_messages STATIC gen/nanopb/blink/v1/blink.pb.c)
target_include_directories(blink_messages PUBLIC gen/nanopb)
target_link_libraries(blink_messages PUBLIC tpp::link_nanopb PRIVATE blink_warnings)

# The generated application (gen/firmware: the C header, and app.hpp, which calls the owner's C functions), Link's generated code, the library and the messages.
add_library(blink_base INTERFACE)
target_include_directories(blink_base INTERFACE gen/firmware gen/link)
target_link_libraries(blink_base INTERFACE blink_messages tpp::firmware tpp::link_cpp)
target_compile_options(blink_base INTERFACE $<$<COMPILE_LANGUAGE:CXX>:-fno-exceptions -fno-rtti>)

# The owner's file: C11, with the warnings as errors.
add_library(blink_app STATIC app/app.c)
target_link_libraries(blink_app PUBLIC blink_base PRIVATE blink_warnings)

# The device program for a computer: the app on the simulated chip over a serial line (gen/firmware/blink.main.cpp).
add_executable(blink_device gen/firmware/blink.main.cpp)
target_link_libraries(blink_device PRIVATE blink_app tpp::firmware_hw_sim tpp_link_serial blink_warnings)

# The tests: the same app on the simulated chip, a host on the other end of Link's memory wire (test/). googletest when installed, else Link's stand-in.
enable_testing()
find_package(Threads REQUIRED)
find_package(GTest QUIET)
if(GTest_FOUND)
  set(blink_gtest GTest::gtest_main)
else()
  add_library(blink_minigtest STATIC "${TPP_RUNTIME_CPP}/link/tests/minigtest/gtest_main.cc")
  target_include_directories(blink_minigtest PUBLIC "${TPP_RUNTIME_CPP}/link/tests/minigtest")
  set(blink_gtest blink_minigtest)
endif()
set(blink_shared "${CMAKE_CURRENT_LIST_DIR}/../blink") # the tests and the computer's program are those of the C++ project, file for file
function(blink_c_test name app)
  add_executable(${name} ${ARGN} "${blink_shared}/test/host.cpp")
  target_include_directories(${name} PRIVATE test "${blink_shared}/test" gen/test "${TPP_RUNTIME_CPP}")
  target_link_libraries(${name} PRIVATE ${app} tpp::firmware_hw_sim tpp_link_memory ${blink_gtest} Threads::Threads blink_warnings)
  add_test(NAME ${name} COMMAND ${name})
endfunction()
blink_c_test(blink_c_test blink_app "${blink_shared}/test/blink_test.cpp" "${blink_shared}/test/life_test.cpp" "${blink_shared}/test/bad_test.cpp")
blink_c_test(blink_c_small_test blink_base test/small_test.cpp test/small_app.c) # another app: a method left out, the optional functions
# The same app.c with the claim on: the files of the plugin's test case "claim-c", which has a button too, in front of gen/firmware (Blink itself has no claim).
add_executable(blink_c_claim_test "${blink_shared}/test/claim_test.cpp" "${blink_shared}/test/host.cpp" app/app.c)
target_include_directories(blink_c_claim_test BEFORE PRIVATE ../../plugin/testdata/claim-c/golden/gen/firmware "${blink_shared}/test" gen/test "${TPP_RUNTIME_CPP}")
target_link_libraries(blink_c_claim_test PRIVATE blink_base tpp::firmware_hw_sim tpp_link_memory ${blink_gtest} Threads::Threads blink_warnings)
add_test(NAME blink_c_claim_test COMMAND blink_c_claim_test)

# The program of the computer: blink_ctl PORT get|on|off (a stand-in for the later fwctl), and the end-to-end test: the real device and the real blink_ctl on a
# pair of pseudo-terminals that pty_wire joins (test/e2e.sh). Not on a platform without pseudo-terminals.
add_executable(blink_ctl "${blink_shared}/host/blink_ctl.cpp")
target_include_directories(blink_ctl PRIVATE gen/test)
target_link_libraries(blink_ctl PRIVATE blink_app tpp_link_serial blink_warnings)
add_executable(pty_wire "${blink_shared}/test/pty_wire.c")
target_compile_options(pty_wire PRIVATE -Wall -Wextra -Wpedantic -Werror)
add_test(NAME blink_c_e2e COMMAND sh "${blink_shared}/test/e2e.sh" $<TARGET_FILE:blink_device> $<TARGET_FILE:blink_ctl> $<TARGET_FILE:pty_wire>)
set_tests_properties(blink_c_e2e PROPERTIES TIMEOUT 120)
