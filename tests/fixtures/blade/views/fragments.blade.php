@extends('layouts.fragments-base')
@section('title', 'Frag <T>')
@section('content')
<ul>
@fragment('list')
@foreach($items as $item)
<li>{{ $item }}</li>
@endforeach
@endfragment
</ul>
<p>@fragment('card')<b>{{ $name }}</b> @fragment('inner')[{{ $name }}]@endfragment @endfragment</p>
@fragment('repeat')A @endfragment @fragment('repeat')B @endfragment
@endsection
