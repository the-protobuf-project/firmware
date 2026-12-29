# The tests of the gadget in C, which host/CMakeLists.txt takes in: the tests of the C++ project, file for file, on app/app.c, and those of small/, which has an app of its own.
set(gadget_shared "${tpp_root}/../parts/test")
function(gadget_c_test name)
  add_executable(${name} ${ARGN} "${gadget_shared}/host.cpp")
  target_include_directories(${name} PRIVATE "${gadget_shared}" "${tpp_root}/gen/test" "${TPP_RUNTIME_CPP}")
  target_link_libraries(${name} PRIVATE gadget_app tpp::firmware_hw_sim tpp_link_memory ${tpp_gtest} Threads::Threads gadget_warnings)
  add_test(NAME ${name} COMMAND ${name})
endfunction()
gadget_c_test(gadget_c_test "${gadget_shared}/parts_test.cpp" "${gadget_shared}/hold_test.cpp")
# small_app.c has the table gadget_app_handlers, so the linker takes nothing of app/app.c from the library gadget_app.
gadget_c_test(gadget_c_small_test "${CMAKE_CURRENT_LIST_DIR}/small/small_test.cpp" "${CMAKE_CURRENT_LIST_DIR}/small/small_app.c")
