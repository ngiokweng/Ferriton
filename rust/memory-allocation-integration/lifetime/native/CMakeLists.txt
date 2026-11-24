cmake_minimum_required(VERSION 3.20)
project(ferriton_memory_allocation_lifetime LANGUAGES CXX)
get_filename_component(REPO "${CMAKE_CURRENT_SOURCE_DIR}/../../../.." ABSOLUTE)
set(TRITON_SOURCE "${REPO}/rust/oracle-native/triton-pinned")
set(TRITON_RELEASE "${REPO}/rust/oracle-native/triton-507-build/src/libtriton/Release")
add_library(memory_allocation_lifetime SHARED observe.cpp)
target_compile_features(memory_allocation_lifetime PRIVATE cxx_std_17)
target_include_directories(memory_allocation_lifetime PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${REPO}/rust/oracle-native/triton-507-build/src/libtriton/includes"
    "${REPO}/rust/oracle-native/capstone-507-prefix/include")
target_link_libraries(memory_allocation_lifetime PRIVATE "${TRITON_RELEASE}/triton.lib")
add_custom_command(TARGET memory_allocation_lifetime POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different "${TRITON_RELEASE}/triton.dll"
        "$<TARGET_FILE_DIR:memory_allocation_lifetime>/triton.dll"
    COMMAND ${CMAKE_COMMAND} -E copy_if_different "${TRITON_RELEASE}/capstone.dll"
        "$<TARGET_FILE_DIR:memory_allocation_lifetime>/capstone.dll")
