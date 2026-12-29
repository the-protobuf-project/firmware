# The sender for a computer. Needs tpp::updates_host, ota_release_file (../release) and the serial driver of Link. It takes the updates service alone, so it knows no application.
add_library(ota_sender STATIC port.c send.c words.c)
target_include_directories(ota_sender PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}" "${TPP_RUNTIME_CPP}")
target_link_libraries(ota_sender PUBLIC tpp::updates_host tpp_link_serial tpp::link PRIVATE ota_release_file ota_warnings)
add_executable(ota_send ota_send.c)
target_link_libraries(ota_send PRIVATE ota_sender ota_warnings)
