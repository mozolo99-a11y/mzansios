cmake_minimum_required(VERSION 3.24)
project(mzansi-app-installer VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)

include(CTest)

find_package(Qt6 6.10 REQUIRED COMPONENTS Core Gui Qml Quick DBus)

add_executable(mzansi-app-installer
    src/main.cpp
    src/installerbackend.cpp
    src/installerbackend.hpp
    resources.qrc
)
target_compile_features(mzansi-app-installer PRIVATE cxx_std_20)
target_link_libraries(mzansi-app-installer
    PRIVATE
        Qt6::Core
        Qt6::Gui
        Qt6::Qml
        Qt6::Quick
        Qt6::DBus
)

install(TARGETS mzansi-app-installer RUNTIME DESTINATION bin)
install(FILES data/mzansi-app-installer.desktop DESTINATION share/applications)
