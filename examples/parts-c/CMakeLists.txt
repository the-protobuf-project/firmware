# The gadget in C for a computer: the owner's app/app.c on the simulated chip, the device program, and the tests of ../parts over Link's memory wire: the same test
# program as the C++ app has. Out of tree only; the paths are yours, none is written here:
#   cmake -S . -B BUILD -DTPP_RUNTIME_CPP=<runtime-cpp checkout> -DTPP_NANOPB_DIR=<nanopb 0.4 folder>
#   cmake --build BUILD && ctest --test-dir BUILD --output-on-failure        (add -DTPP_SANITIZE=ON for AddressSanitizer and UndefinedBehaviorSanitizer)
cmake_minimum_required(VERSION 3.20)
project(gadget_c LANGUAGES C CXX)

set(TPP_RUNTIME_CPP "" CACHE PATH "The runtime-cpp checkout that holds link/ and firmware/ (never downloaded)")
set(TPP_NANOPB_DIR "" CACHE PATH "The nanopb 0.4 folder with pb.h and pb_encode.c (never downloaded)")
set(TPP_WIRING "firmware.yaml" CACHE STRING "The wiring file of this build, relative to this folder")
option(TPP_SANITIZE "Build everything with AddressSanitizer and UndefinedBehaviorSanitizer" OFF)
foreach(var TPP_RUNTIME_CPP TPP_NANOPB_DIR)
  if(NOT ${var} OR NOT IS_DIRECTORY "${${var}}")
    message(FATAL_ERROR "gadget: set -D${var}=<folder> (see README.md); now '${${var}}'")
  endif()
endforeach()
if(NOT EXISTS "${TPP_NANOPB_DIR}/pb_encode.c")
  message(FATAL_ERROR "gadget: TPP_NANOPB_DIR has no pb_encode.c: it must be the folder of a nanopb 0.4 checkout")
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
  message(FATAL_ERROR "gadget: Link built no nanopb adapter from TPP_NANOPB_DIR")
endif()

# Our files: the warnings of Link, as errors.
add_library(gadget_warnings INTERFACE)
target_compile_options(gadget_warnings INTERFACE -Wall -Wextra -Wpedantic -Wconversion -Wshadow -Werror)

# The messages, as nanopb's generator wrote them (gen/nanopb).
add_library(gadget_messages STATIC gen/nanopb/gadget/v1/gadget.pb.c)
target_include_directories(gadget_messages PUBLIC gen/nanopb)
target_link_libraries(gadget_messages PUBLIC tpp::link_nanopb PRIVATE gadget_warnings)

# The generated application (gen/firmware: the C header, and app.hpp, which calls the owner's C functions), Link's generated code, the library and the messages.
add_library(gadget_base INTERFACE)
target_include_directories(gadget_base INTERFACE gen/firmware gen/link)
target_link_libraries(gadget_base INTERFACE gadget_messages tpp::firmware tpp::link_cpp)
target_compile_options(gadget_base INTERFACE $<$<COMPILE_LANGUAGE:CXX>:-fno-exceptions -fno-rtti>)

# The owner's file: C11, with the warnings as errors.
add_library(gadget_app STATIC app/app.c)
target_link_libraries(gadget_app PUBLIC gadget_base PRIVATE gadget_warnings)

# The device program for a computer: the app on the simulated chip over a serial line (gen/firmware/gadget.main.cpp).
add_executable(gadget_device gen/firmware/gadget.main.cpp)
target_link_libraries(gadget_device PRIVATE gadget_app tpp::firmware_hw_sim tpp_link_serial gadget_warnings)

# The tests: the same app on the simulated chip, a host on the other end of Link's memory wire (test/). googletest when installed, else Link's stand-in.
enable_testing()
find_package(Threads REQUIRED)
find_package(GTest QUIET)
if(GTest_FOUND)
  set(gadget_gtest GTest::gtest_main)
else()
  add_library(gadget_minigtest STATIC "${TPP_RUNTIME_CPP}/link/tests/minigtest/gtest_main.cc")
  target_include_directories(gadget_minigtest PUBLIC "${TPP_RUNTIME_CPP}/link/tests/minigtest")
  set(gadget_gtest gadget_minigtest)
endif()
set(gadget_shared "${CMAKE_CURRENT_LIST_DIR}/../parts/test") # the test and the host are those of the C++ project, file for file
function(gadget_c_test name app)
  add_executable(${name} ${ARGN} "${gadget_shared}/host.cpp")
  target_include_directories(${name} PRIVATE test "${gadget_shared}" gen/test "${TPP_RUNTIME_CPP}")
  target_link_libraries(${name} PRIVATE ${app} tpp::firmware_hw_sim tpp_link_memory ${gadget_gtest} Threads::Threads gadget_warnings)
  add_test(NAME ${name} COMMAND ${name})
endfunction()
gadget_c_test(gadget_c_test gadget_app "${gadget_shared}/parts_test.cpp" "${gadget_shared}/hold_test.cpp")
gadget_c_test(gadget_c_small_test gadget_base test/small_test.cpp test/small_app.c) # another app: a method and an event left out, a part used from an event
