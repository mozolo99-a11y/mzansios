/*
 * Mzansi OS M4 demo application fixture.
 *
 * A deliberately tiny original Win32 GUI-subsystem executable built from this
 * project's source with MinGW-w64. It has no third-party or Microsoft code.
 * When launched it appends one line to
 *   %APPDATA%\MzansiDemo\launch.log
 * recording its command line and, if a file argument was supplied, whether
 * that file could be read and its first bytes. This lets the M4 acceptance
 * tests prove that a registered application really ran inside its isolated
 * prefix and that a file-association argument reached it.
 */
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

    /* The command line starts with the program name; skip it (quoted or not). */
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
        cursor++;
        while (*cursor != '\0' && *cursor != '"' && index + 1 < MAX_PATH) {
            unquoted[index++] = *cursor++;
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
            /* Quoted argument needs a NUL-terminated copy; log_argument_file handles it. */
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
    wsprintfA(line, "pid=%lu\r\n", (unsigned long)GetCurrentProcessId());
    length = cstrlen(line);
    append(log_file, line, length);
    CloseHandle(log_file);
    return 0;
}
