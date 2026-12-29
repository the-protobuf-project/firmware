# The test of the dial in C, which host/CMakeLists.txt takes in: the test and the host of the C++ project, file for file, on app/app.c.
set(dial_shared "${tpp_root}/../dial/test")
add_executable(dial_c_test "${dial_shared}/dial_test.cpp" "${dial_shared}/host.cpp")
target_include_directories(dial_c_test PRIVATE "${dial_shared}" "${tpp_root}/gen/test" "${TPP_RUNTIME_CPP}")
target_link_libraries(dial_c_test PRIVATE dial_app tpp::firmware_hw_sim tpp_link_memory ${tpp_gtest} Threads::Threads dial_warnings)
add_test(NAME dial_c_test COMMAND dial_c_test)
