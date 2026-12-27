# Dial in C for a computer: the owner's app/app.c with its settings on the simulated chip, the device program, and the tests of ../dial over Link's memory wire.
# Out of tree only; the paths are yours, none is written here:
#   cmake -S . -B BUILD -DTPP_RUNTIME_CPP=<runtime-cpp checkout> -DTPP_NANOPB_DIR=<nanopb 0.4 folder>
#   cmake --build BUILD && ctest --test-dir BUILD --output-on-failure        (add -DTPP_SANITIZE=ON for AddressSanitizer and UndefinedBehaviorSanitizer)
# gen/ is made from firmware.yaml and the proto: after a change of it run "fw generate --project ." ("fw generate --check" says whether it is current).
cmake_minimum_required(VERSION 3.20)
project(dial_c LANGUAGES C CXX)

set(TPP_RUNTIME_CPP "" CACHE PATH "The runtime-cpp checkout that holds link/ and firmware/ (never downloaded)")
set(TPP_NANOPB_DIR "" CACHE PATH "The nanopb 0.4 folder with pb.h and pb_encode.c (never downloaded)")
option(TPP_SANITIZE "Build everything with AddressSanitizer and UndefinedBehaviorSanitizer" OFF)
if(NOT EXISTS "${TPP_RUNTIME_CPP}/firmware/CMakeLists.txt")
  message(FATAL_ERROR "dial: set -DTPP_RUNTIME_CPP=<runtime-cpp checkout>; now '${TPP_RUNTIME_CPP}'")
endif()
if(NOT EXISTS "${TPP_NANOPB_DIR}/pb_encode.c")
  message(FATAL_ERROR "dial: set -DTPP_NANOPB_DIR=<nanopb 0.4 folder with pb_encode.c>; now '${TPP_NANOPB_DIR}'")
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
  message(FATAL_ERROR "dial: Link built no nanopb adapter from TPP_NANOPB_DIR")
endif()

# Our files: the warnings of Link, as errors.
add_library(dial_warnings INTERFACE)
target_compile_options(dial_warnings INTERFACE -Wall -Wextra -Wpedantic -Wconversion -Wshadow -Werror)

# The messages of the project and of the standard service, as nanopb's generator wrote them.
include("${CMAKE_CURRENT_LIST_DIR}/cmake/messages.cmake")
add_library(dial_messages STATIC ${dial_messages})
target_include_directories(dial_messages PUBLIC gen/nanopb)
target_link_libraries(dial_messages PUBLIC tpp::link_nanopb PRIVATE dial_warnings)

# The application: the owner's app/app.c (C11), the generated base (gen/firmware), Link's generated code (gen/link), and the standard service, which the library gives as sources
# (tpp::firmware_device) because it is compiled against this project's messages and table.
add_library(dial_app STATIC app/app.c)
target_include_directories(dial_app PUBLIC gen/firmware gen/link)
target_link_libraries(dial_app PUBLIC dial_messages tpp::firmware tpp::link_cpp PRIVATE tpp::firmware_device dial_warnings)
target_include_directories(dial_app PUBLIC "$<TARGET_PROPERTY:tpp::firmware_device,INTERFACE_INCLUDE_DIRECTORIES>")
target_compile_options(dial_app PUBLIC $<$<COMPILE_LANGUAGE:CXX>:-fno-exceptions -fno-rtti>)

# The device program for a computer: the app on the simulated chip over a serial line (gen/firmware/dial.main.cpp).
add_executable(dial_device gen/firmware/dial.main.cpp)
target_link_libraries(dial_device PRIVATE dial_app tpp::firmware_hw_sim tpp_link_serial dial_warnings)

# The tests: the same app on the simulated chip, a host on the other end of Link's memory wire (test/). googletest when installed, else Link's stand-in.
enable_testing()
find_package(Threads REQUIRED)
find_package(GTest QUIET)
if(GTest_FOUND)
  set(dial_gtest GTest::gtest_main)
else()
  add_library(dial_minigtest STATIC "${TPP_RUNTIME_CPP}/link/tests/minigtest/gtest_main.cc")
  target_include_directories(dial_minigtest PUBLIC "${TPP_RUNTIME_CPP}/link/tests/minigtest")
  set(dial_gtest dial_minigtest)
endif()
set(dial_shared "${CMAKE_CURRENT_LIST_DIR}/../dial/test") # the test and the host are those of the C++ project, file for file
add_executable(dial_c_test "${dial_shared}/dial_test.cpp" "${dial_shared}/host.cpp")
target_include_directories(dial_c_test PRIVATE "${dial_shared}" gen/test "${TPP_RUNTIME_CPP}")
target_link_libraries(dial_c_test PRIVATE dial_app tpp::firmware_hw_sim tpp_link_memory ${dial_gtest} Threads::Threads dial_warnings)
add_test(NAME dial_c_test COMMAND dial_c_test)
