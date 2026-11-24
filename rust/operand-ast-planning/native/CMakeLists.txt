cmake_minimum_required(VERSION 3.20)
project(ferriton_operand_ast_oracle LANGUAGES CXX)
get_filename_component(REPO "${CMAKE_CURRENT_SOURCE_DIR}/../../.." ABSOLUTE)
set(TRITON_SOURCE "${REPO}/rust/oracle-native/triton-pinned" CACHE PATH "Pinned source")
set(TRITON_BUILD "${REPO}/rust/oracle-native/triton-507-build" CACHE PATH "Pinned build")
set(TRITON_RELEASE "${TRITON_BUILD}/src/libtriton/Release")
add_library(operand_ast_oracle SHARED observe.cpp)
target_compile_features(operand_ast_oracle PRIVATE cxx_std_17)
target_include_directories(operand_ast_oracle PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${TRITON_BUILD}/src/libtriton/includes"
    "${REPO}/rust/oracle-native/capstone-507-prefix/include")
target_link_libraries(operand_ast_oracle PRIVATE "${TRITON_RELEASE}/triton.lib")
add_custom_command(TARGET operand_ast_oracle POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different "${TRITON_RELEASE}/triton.dll"
        "$<TARGET_FILE_DIR:operand_ast_oracle>/triton.dll"
    COMMAND ${CMAKE_COMMAND} -E copy_if_different "${TRITON_RELEASE}/capstone.dll"
        "$<TARGET_FILE_DIR:operand_ast_oracle>/capstone.dll")
add_library(operand_ast_witness_oracle SHARED witness.cpp)
target_compile_features(operand_ast_witness_oracle PRIVATE cxx_std_17)
target_include_directories(operand_ast_witness_oracle PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${TRITON_BUILD}/src/libtriton/includes"
    "${REPO}/rust/oracle-native/capstone-507-prefix/include")
target_link_libraries(operand_ast_witness_oracle PRIVATE "${TRITON_RELEASE}/triton.lib")
