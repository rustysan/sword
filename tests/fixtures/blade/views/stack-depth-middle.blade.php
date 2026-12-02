@extends('stack-outer')
@section('body')
<x-stack-other />
@push('scripts')<b>middle-before</b>@endpush
@push('scripts')<b>middle-after</b>@endpush
@yield('content')
@endsection
