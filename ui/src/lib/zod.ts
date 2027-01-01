import { z } from "zod";

// zod compiles fast parsers with `new Function` when the page allows it, and
// its probe for that permission breaks a Content-Security-Policy without
// 'unsafe-eval'. Every module that builds a schema imports zod from here.
z.config({ jitless: true });

export { z };
