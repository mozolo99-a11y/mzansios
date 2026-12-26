cmake_minimum_required(VERSION 3.24)
project(mzansi-settings VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)

include(CTest)

find_package(Qt6 6.10 REQUIRED COMPONENTS Core Gui Qml Quick)

add_executable(mzansi-settings
    src/main.cpp
    src/settingsbackend.cpp
    src/settingsbackend.hpp
    resources.qrc
)
target_compile_features(mzansi-settings PRIVATE cxx_std_20)
target_link_libraries(mzansi-settings
    PRIVATE
        Qt6::Core
        Qt6::Gui
        Qt6::Qml
        Qt6::Quick
)

install(TARGETS mzansi-settings RUNTIME DESTINATION bin)
install(FILES data/mzansi-settings.desktop DESTINATION share/applications)

if(BUILD_TESTING)
    find_package(Qt6 6.10 REQUIRED COMPONENTS Test)
    add_executable(test_settingsbackend
        tests/test_settingsbackend.cpp
        src/settingsbackend.cpp
        src/settingsbackend.hpp
        resources.qrc
    )
    target_include_directories(test_settingsbackend PRIVATE src)
    target_link_libraries(test_settingsbackend PRIVATE Qt6::Core Qt6::Test)
    add_test(NAME mzansi_settings_backend COMMAND test_settingsbackend)
endif()
