@props(['title' => 'Default title', 'level' => 'info'])
<section {{ $attributes->merge(['id' => 'default-id', 'class' => 'panel']) }}><h1>{{ $title }}</h1><aside>{{ $header }}</aside><div>{{ $slot }}</div><small>{{ $level }}</small></section>
