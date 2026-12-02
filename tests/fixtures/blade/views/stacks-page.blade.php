@extends('stack-base')
@section('content')
@push('scripts')<script>before:{{ $name }}</script>@endpush
<x-stack-widget label="one" /><x-stack-widget label="two" />
@push('scripts')<script>after</script>@endpush
@if($show) @push('scripts')<script>hidden</script>@endpush @endif
@endsection
