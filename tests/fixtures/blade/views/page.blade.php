@extends('layouts.app')
@section('content')
<x-panel title="Component title" :level="$level" class="featured" id="orders"><x-slot name="header">Hello {{ $customer }} / {{ $title }}</x-slot><p>For {{ $customer }} / {{ $title }}</p></x-panel>
@endsection
