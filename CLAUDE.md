# Project

## Coding Style

It's vital that the code is clear and have clearly separated concerns. It's way
more important to be clear than to be concise or performant. An example is when
we divide things up in layers; it can be more beneficial to write clear input/output
structs and map between them, even though that requires more boilerplate. The idea
is that if things do 1 thing, they're easy to skim and understand.

Also do NOT provide meta commentary in the code. Do not comment just general code
at all, unless told otherwise. Functions are okay, but only general comments about
the current behavior. Example:

BAD: "
// Takes two numbers – not three as before! – and adds them together.
// Does not expose the numberAdder dependency to the caller.
"

GOOD: "
// Takes two numbers and adds them together
"

