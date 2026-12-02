@extends('layouts.sections-mid')
@section('title', 'Child <title>')
@section('sidebar')child-side[@parent]@endsection
@section('content')C:{{ $name }}@endsection
@section('list')child-list|@endsection
@section('over')child-over @endsection
@section('quiet')child-quiet|@endsection
@section('blank')   @endsection
