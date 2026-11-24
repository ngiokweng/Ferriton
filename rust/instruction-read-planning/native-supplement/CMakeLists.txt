cmake_minimum_required(VERSION 3.20)
project(ferriton_instruction_read_supplement LANGUAGES CXX)
get_filename_component(REPO "${CMAKE_CURRENT_SOURCE_DIR}/../../.." ABSOLUTE)
set(TRITON_SOURCE "${REPO}/rust/oracle-native/triton-pinned" CACHE PATH "Pinned source")
set(TRITON_BUILD "${REPO}/rust/oracle-native/triton-507-build" CACHE PATH "Pinned build")
set(TRITON_RELEASE "${TRITON_BUILD}/src/libtriton/Release")
add_library(instruction_read_supplement SHARED observe.cpp)
target_compile_features(instruction_read_supplement PRIVATE cxx_std_17)
target_include_directories(instruction_read_supplement PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${TRITON_BUILD}/src/libtriton/includes"
    "${REPO}/rust/oracle-native/capstone-507-prefix/include")
target_link_libraries(instruction_read_supplement PRIVATE "${TRITON_RELEASE}/triton.lib")
add_custom_command(TARGET instruction_read_supplement POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different "${TRITON_RELEASE}/triton.dll"
        "$<TARGET_FILE_DIR:instruction_read_supplement>/triton.dll"
    COMMAND ${CMAKE_COMMAND} -E copy_if_different "${TRITON_RELEASE}/capstone.dll"
        "$<TARGET_FILE_DIR:instruction_read_supplement>/capstone.dll")
