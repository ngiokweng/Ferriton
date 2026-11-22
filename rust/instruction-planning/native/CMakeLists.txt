cmake_minimum_required(VERSION 3.20)
project(ferriton_instruction_oracle LANGUAGES CXX)
foreach(required TRITON_SOURCE TRITON_BUILD TRITON_CAPSTONE_INCLUDE)
    if(NOT DEFINED ${required})
        message(FATAL_ERROR "Set ${required} to the pinned oracle location.")
    endif()
endforeach()
find_package(Python3 COMPONENTS Interpreter Development.Module REQUIRED)
set(generator "${CMAKE_CURRENT_SOURCE_DIR}/../generate_native.py")
set(generated "${CMAKE_CURRENT_BINARY_DIR}/instruction.cpp")
execute_process(COMMAND "${Python3_EXECUTABLE}" "${generator}" "${generated}"
    COMMAND_ERROR_IS_FATAL ANY)
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS
    "${generator}" "${CMAKE_CURRENT_SOURCE_DIR}/instruction.inc")
Python3_add_library(_instruction_oracle MODULE "${generated}")
set(fingerprints "")
foreach(source ast/ast.cpp ast/astContext.cpp ast/representations/astRepresentation.cpp
        ast/representations/astSmtRepresentation.cpp ast/representations/astPythonRepresentation.cpp
        ast/representations/astPcodeRepresentation.cpp engines/symbolic/symbolicExpression.cpp
        engines/symbolic/symbolicVariable.cpp arch/memoryAccess.cpp arch/bitsVector.cpp
        includes/triton/ast.hpp includes/triton/astContext.hpp includes/triton/symbolicExpression.hpp
        includes/triton/memoryAccess.hpp includes/triton/astEnums.hpp
        engines/symbolic/pathConstraint.cpp includes/triton/pathConstraint.hpp
        arch/instruction.cpp includes/triton/instruction.hpp
        arch/operandWrapper.cpp includes/triton/operandWrapper.hpp)
    file(SHA256 "${TRITON_SOURCE}/src/libtriton/${source}" hash)
    string(APPEND fingerprints "${source}=${hash}|")
endforeach()
target_compile_definitions(_instruction_oracle PRIVATE SOURCE_FINGERPRINTS="${fingerprints}")
target_compile_features(_instruction_oracle PRIVATE cxx_std_17)
target_include_directories(_instruction_oracle PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${TRITON_BUILD}/src/libtriton/includes"
    "${TRITON_CAPSTONE_INCLUDE}")
target_link_libraries(_instruction_oracle PRIVATE "${TRITON_BUILD}/src/libtriton/Release/triton.lib")
add_custom_command(TARGET _instruction_oracle POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different
        "${TRITON_BUILD}/src/libtriton/Release/triton.dll"
        "$<TARGET_FILE_DIR:_instruction_oracle>/triton.dll")
