# The release of an image, on a computer: the file, the key pairs, the signatures, and the command ota_release. Needs tpp::updates, tpp_link_nanopb and ota_crypto (../crypto).
file(GLOB_RECURSE ota_release_messages CONFIGURE_DEPENDS "${CMAKE_CURRENT_SOURCE_DIR}/gen/*.pb.c") # made by generate.sh
add_library(ota_release_file STATIC release.c device_part.c make.c files.c sign.c ${ota_release_messages})
target_include_directories(ota_release_file PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}" "${CMAKE_CURRENT_SOURCE_DIR}/gen")
target_link_libraries(ota_release_file PUBLIC tpp::updates tpp_link_nanopb ota_crypto PRIVATE ota_mbedtls ota_warnings)
add_executable(ota_release ota_release.c)
target_link_libraries(ota_release PRIVATE ota_release_file ota_warnings)
