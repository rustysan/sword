---
title: Expression contract
weight: 15
---

These rules apply to escaped `{{ expression }}` interpolation, `@if` / `@elseif` conditions, and bound component props such as `:total="order.total"`. They operate on serializable JSON-like values. Identifiers and dot or bracket lookup are supported; `none`, `true`, and `false` are literals. For example:

```html
@if(order.total)<p>{{ order.customer.name }}</p>@endif
<x-order-row :order="order" />
```

- **Truthiness.** `false`, null, numeric zero, an empty string, an empty array, and an empty object are false. `"0"` and all other nonempty strings are true; nonempty arrays and objects are true.
  *Blade/PHP:* The common scalar and array cases match. PHP treats `"0"` as false and an empty object as true.
- **Missing and null.** An evaluated missing variable, field, or index produces `Error::Render` in these contexts. An explicit null is a value: it is false and equals `none`. Accessing a field on null is an error. A bound prop is checked even if its component never uses it.
  *Blade/PHP:* Sword's strict missing-value errors deliberately differ from PHP warning/coercion behavior.
- **Defined test.** `x is defined` is false for a missing `x`; `obj.field is defined` is false for a missing field when `obj` exists, and true for an explicit null field. Accessing a field on a missing base still errors.
  *Blade/PHP:* Sword syntax; this is not PHP syntax.
- **Equality.** `==` and `!=` compare null only equal to null; arrays and objects compare structurally within their own types. Numbers compare numerically, with `false == 0` and `true == 1`; strings do not coerce to numbers.
  *Blade/PHP:* PHP's loose equality performs additional coercions: for example, `1 == "1"` and `null == false` are true in PHP and false in Sword.
- **Ordering.** `<`, `<=`, `>`, and `>=` compare numbers numerically and strings lexicographically.
  *Blade/PHP:* Matches the covered same-type Blade comparisons. Mixed-type ordering is outside this contract.
- **Boolean operators.** `not` returns a boolean. `and` and `or` short-circuit left to right and return the selected operand, rather than forcing a boolean: `"0" or "fallback"` returns `"0"`. The skipped operand is not evaluated.
  *Blade/PHP:* Short-circuiting matches PHP; operand-returning `and` / `or` results and spelling differ from PHP's boolean operators.
- **Interpolation.** Strings are HTML-escaped. Null formats as `None`, and booleans as `True` or `False`.
  *Blade/PHP:* Null and boolean text differs from Blade/PHP, which renders null and false as empty strings and true as `1`.

For example, `false and missing.field` succeeds without looking up `missing`; `true and missing.field` returns `Error::Render`. Null is not missing: `{{ order.note }}` renders `None` when the supplied field is null, but errors if the field is absent. In a bound prop, the error occurs when the prop is evaluated, including when the component ignores it.

Other currently accepted expressions—including arithmetic, `in`, tests other than `is defined`, mixed-type ordering, and values formatted as arrays or objects—remain dependent on the private MiniJinja backend and are outside the supported contract. Expressions in other directive positions, including loop iterables, prop defaults, and attribute defaults, are also not yet covered by this contract. These restrictions do not execute PHP.
