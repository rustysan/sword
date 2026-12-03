# Security policy

Please do not report security vulnerabilities in public issues. Use GitHub's private vulnerability reporting on the repository's Security tab so we can investigate privately.

Include the crate version, operating system, a minimal reproduction and the impact you observed. Until a stable release, security fixes are made on the main branch; no older release series is maintained.

Sword treats templates as trusted code: do not render templates supplied by untrusted users. Reports about escaping of view data, the development-only `@dump` directive, or request-data isolation in the Laravel adapter are in scope.
