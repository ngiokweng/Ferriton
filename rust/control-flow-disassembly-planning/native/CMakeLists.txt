cmake_minimum_required(VERSION 3.20)
project(ferriton_control_flow_disassembly_oracle LANGUAGES CXX)
get_filename_component(REPO "${CMAKE_CURRENT_SOURCE_DIR}/../../.." ABSOLUTE)
set(TRITON_SOURCE "${REPO}/rust/oracle-native/triton-pinned")
set(TRITON_RELEASE "${REPO}/rust/oracle-native/triton-507-build/src/libtriton/Release")
add_library(control_flow_disassembly_oracle SHARED observe.cpp)
target_compile_features(control_flow_disassembly_oracle PRIVATE cxx_std_17)
target_compile_options(control_flow_disassembly_oracle PRIVATE /utf-8)
target_include_directories(control_flow_disassembly_oracle PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${REPO}/rust/oracle-native/triton-507-build/src/libtriton/includes"
    "${REPO}/rust/oracle-native/capstone-507-prefix/include")
target_link_libraries(control_flow_disassembly_oracle PRIVATE "${TRITON_RELEASE}/triton.lib")
add_custom_command(TARGET control_flow_disassembly_oracle POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different "${TRITON_RELEASE}/triton.dll"
        "$<TARGET_FILE_DIR:control_flow_disassembly_oracle>/triton.dll"
    COMMAND ${CMAKE_COMMAND} -E copy_if_different "${TRITON_RELEASE}/capstone.dll"
        "$<TARGET_FILE_DIR:control_flow_disassembly_oracle>/capstone.dll")
