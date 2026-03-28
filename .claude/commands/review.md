Review the code in this repository for quality, security, and alignment with the Black Hat Rust book.

Focus area (optional): $ARGUMENTS

Instructions:
1. If a focus area is specified, review only that area. Otherwise review recent changes or the most recent chapter directory.
2. Check for:
   - **Rust idioms**: Is the code idiomatic? Proper error handling? Using Result/Option correctly?
   - **Security**: Any actual vulnerabilities introduced? Unsafe code properly justified?
   - **Book alignment**: Does the code follow the patterns taught in the relevant chapter?
   - **Clippy/fmt**: Would `cargo clippy` or `cargo fmt` flag anything?
   - **Testing**: Are there tests? Should there be?
3. Provide feedback as:
   - Must fix (blocking issues)
   - Should fix (non-idiomatic or risky patterns)
   - Nice to have (style improvements)
4. For each issue, show the fix inline
5. Keep it concise — don't praise what's already good unless it's notably well done
