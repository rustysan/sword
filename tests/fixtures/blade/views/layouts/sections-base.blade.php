<title>@yield('title', 'Default <title>')</title>
<aside>@section('sidebar')base-side @show</aside>
<main>@yield('content')</main>
<list>@section('list')base-list @append</list>
<over>@section('over')base-over @overwrite</over>
<stop>@section('quiet')base-quiet @stop</stop>@yield('quiet')
@hasSection('footer')<footer>@yield('footer')</footer>@endif
@sectionMissing('footer')<p>no footer</p>@endif
@hasSection('blank')has-blank @else no-blank @endif
[@yield('missing')][@yield('missing2', 'dflt <b>')][@yield('later', $fallback)]
[@@parent]
(@yield('list'))(@yield('over'))
