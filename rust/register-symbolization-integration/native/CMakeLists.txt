cmake_minimum_required(VERSION 3.20)
project(ferriton_register_symbolization_supplement LANGUAGES CXX)
get_filename_component(REPO "${CMAKE_CURRENT_SOURCE_DIR}/../../.." ABSOLUTE)
set(TRITON_SOURCE "${REPO}/rust/oracle-native/triton-pinned")
set(TRITON_RELEASE "${REPO}/rust/oracle-native/triton-507-build/src/libtriton/Release")
add_library(register_symbolization_supplement SHARED observe.cpp)
target_compile_features(register_symbolization_supplement PRIVATE cxx_std_17)
target_include_directories(register_symbolization_supplement PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${REPO}/rust/oracle-native/triton-507-build/src/libtriton/includes"
    "${REPO}/rust/oracle-native/capstone-507-prefix/include")
target_link_libraries(register_symbolization_supplement PRIVATE "${TRITON_RELEASE}/triton.lib")
add_custom_command(TARGET register_symbolization_supplement POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different "${TRITON_RELEASE}/triton.dll"
        "$<TARGET_FILE_DIR:register_symbolization_supplement>/triton.dll"
    COMMAND ${CMAKE_COMMAND} -E copy_if_different "${TRITON_RELEASE}/capstone.dll"
        "$<TARGET_FILE_DIR:register_symbolization_supplement>/capstone.dll")
