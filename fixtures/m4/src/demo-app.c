/*
 * Mzansi OS M4 demo application fixture.
 *
 * A deliberately tiny original Win32 GUI-subsystem executable built from this
 * project's source with MinGW-w64. It has no third-party or Microsoft code.
 * When launched it appends a line to
 *   %APPDATA%\MzansiDemo\launch.log
 * recording its command line, whether a supplied file argument could be read,
 * whether the real host home and other prefixes are visible through Wine's
 * Z: drive (they must not be inside the sandbox) and whether an outbound
 * network connection succeeds (it must fail unless the app has the network
 * permission). It then sleeps for a few seconds so tests can inspect the
 * running sandbox process/cgroup.
 */
#include <winsock2.h>
#include <windows.h>

static DWORD append(HANDLE file, const char *text, DWORD length) {
    DWORD written = 0;
    WriteFile(file, text, length, &written, NULL);
    return written;
}

static DWORD cstrlen(const char *text) {
    DWORD length = 0;
    while (text[length] != '\0') {
        length++;
    }
    return length;
}

static void log_piece(HANDLE file, const char *text) {
    append(file, text, cstrlen(text));
}

static void log_visibility(HANDLE file) {
    const char *probe_home = "Z:\\home\\mzansi";
    const char *probe_apps = "Z:\\home\\mzansi\\.local\\share\\mzansi\\apps";
    if (GetFileAttributesA(probe_home) != INVALID_FILE_ATTRIBUTES) {
        log_piece(file, "host_home_visible=yes\n");
    } else {
        log_piece(file, "host_home_visible=no\n");
    }
    if (GetFileAttributesA(probe_apps) != INVALID_FILE_ATTRIBUTES) {
        log_piece(file, "host_apps_visible=yes\n");
    } else {
        log_piece(file, "host_apps_visible=no\n");
    }
}

static void log_network(HANDLE file) {
    WSADATA wsa;
    SOCKET sock;
    struct sockaddr_in address;
    u_long nonblocking = 1;
    int result;
    int so_error = 0;
    int so_len = sizeof(so_error);
    fd_set write_set;
    struct timeval timeout;
    const char *verdict = "denied";

    if (WSAStartup(MAKEWORD(2, 2), &wsa) != 0) {
        log_piece(file, "network=probe-unavailable\n");
        return;
    }
    sock = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
    if (sock == INVALID_SOCKET) {
        log_piece(file, "network=probe-unavailable\n");
        WSACleanup();
        return;
    }
    address.sin_family = AF_INET;
    address.sin_port = htons(80);
    address.sin_addr.s_addr = inet_addr("1.1.1.1");
    ioctlsocket(sock, FIONBIO, &nonblocking);
    result = connect(sock, (struct sockaddr *)&address, sizeof(address));
    if (result == 0) {
        verdict = "reachable";
    } else if (WSAGetLastError() == WSAEWOULDBLOCK) {
        FD_ZERO(&write_set);
        FD_SET(sock, &write_set);
        timeout.tv_sec = 1;
        timeout.tv_usec = 0;
        if (select(0, NULL, &write_set, NULL, &timeout) > 0
            && getsockopt(sock, SOL_SOCKET, SO_ERROR, (char *)&so_error, &so_len) == 0
            && so_error == 0) {
            verdict = "reachable";
        }
    }
    log_piece(file, "network=");
    log_piece(file, verdict);
    log_piece(file, "\n");
    closesocket(sock);
    WSACleanup();
}

static void log_argument_file(HANDLE file, const char *path) {
    HANDLE input;
    char buffer[256];
    DWORD read = 0;
    if (path == NULL || path[0] == '\0') {
        return;
    }
    log_piece(file, "arg=");
    log_piece(file, path);
    log_piece(file, " ");
    input = CreateFileA(path, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
    if (input == INVALID_HANDLE_VALUE) {
        log_piece(file, "arg_read=unavailable\n");
        return;
    }
    if (ReadFile(input, buffer, sizeof(buffer) - 1, &read, NULL)) {
        DWORD index;
        for (index = 0; index < read; index++) {
            if (buffer[index] == '\r' || buffer[index] == '\n') {
                buffer[index] = ' ';
            }
        }
        buffer[read] = '\0';
        log_piece(file, "arg_read=ok arg_content=");
        log_piece(file, buffer);
        log_piece(file, "\n");
    } else {
        log_piece(file, "arg_read=error\n");
    }
    CloseHandle(input);
}

int WINAPI WinMain(HINSTANCE instance, HINSTANCE previous, LPSTR command_line, int show) {
    char appdata[MAX_PATH];
    char log_dir[MAX_PATH];
    char log_path[MAX_PATH];
    char line[1024];
    HANDLE log_file;
    DWORD length;
    const char *cursor;
    const char *first_argument = NULL;
    (void)instance;
    (void)previous;
    (void)show;

    if (GetEnvironmentVariableA("APPDATA", appdata, MAX_PATH) == 0) {
        return 1;
    }
    wsprintfA(log_dir, "%s\\MzansiDemo", appdata);
    CreateDirectoryA(log_dir, NULL);
    wsprintfA(log_path, "%s\\launch.log", log_dir);
    log_file = CreateFileA(log_path, FILE_APPEND_DATA, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (log_file == INVALID_HANDLE_VALUE) {
        return 2;
    }

    /* WinMain's lpCmdLine excludes the program name; use the full command
       line from GetCommandLineA() so the log records and parses every argument. */
    command_line = GetCommandLineA();
    cursor = command_line;
    if (cursor == NULL) {
        cursor = "";
    }
    if (*cursor == '"') {
        cursor++;
        while (*cursor != '\0' && *cursor != '"') {
            cursor++;
        }
        if (*cursor == '"') {
            cursor++;
        }
    } else {
        while (*cursor != '\0' && *cursor != ' ' && *cursor != '\t') {
            cursor++;
        }
    }
    while (*cursor == ' ' || *cursor == '\t') {
        cursor++;
    }
    if (*cursor == '"') {
        static char unquoted[MAX_PATH];
        DWORD index = 0;
        const char *scan = cursor + 1;
        while (*scan != '\0' && *scan != '"' && index + 1 < MAX_PATH) {
            unquoted[index++] = *scan++;
        }
        unquoted[index] = '\0';
        first_argument = unquoted;
    } else if (*cursor != '\0') {
        first_argument = cursor;
    }

    log_piece(log_file, "launched command=");
    log_piece(log_file, command_line == NULL ? "" : command_line);
    log_piece(log_file, "\n");
    if (first_argument != NULL) {
        if (*cursor == '"') {
            log_argument_file(log_file, first_argument);
        } else {
            char path[MAX_PATH];
            DWORD index = 0;
            while (first_argument[index] != '\0' && first_argument[index] != ' ' && first_argument[index] != '\t' && index + 1 < MAX_PATH) {
                path[index] = first_argument[index];
                index++;
            }
            path[index] = '\0';
            log_argument_file(log_file, path);
        }
    }
    log_visibility(log_file);
    log_network(log_file);
    wsprintfA(line, "pid=%lu\r\n", (unsigned long)GetCurrentProcessId());
    length = cstrlen(line);
    append(log_file, line, length);
    CloseHandle(log_file);
    /* Keep the sandbox alive briefly so the live test can inspect the bwrap
       process, its user and its cgroup while the application runs. */
    Sleep(2500);
    return 0;
}
