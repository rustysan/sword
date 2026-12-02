@foreach($rows as $row)
[{{ $loop->index }}/{{ $loop->iteration }}/{{ $loop->remaining }}/{{ $loop->count }}/@if($loop->first)F @endif @if($loop->last)L @endif/@if($loop->even)E @endif @if($loop->odd)O @endif/d{{ $loop->depth }}/p @if($loop->parent){{ $loop->parent->iteration }}@else-@endif]
@foreach($row as $cell)<{{ $cell }}:{{ $loop->depth }}{{ $loop->parent->index }}{{ $loop->remaining }}{{ $loop->parent->remaining }}{{ $loop->parent->count }}@if($loop->parent->last)L @endif>@foreach([1] as $deep)<{{ $loop->depth }}{{ $loop->parent->depth }}{{ $loop->parent->parent->iteration }}>@endforeach @endforeach
@forelse($row as $cell)@empty<empty d{{ $loop->depth }} i{{ $loop->index }}>@endforelse
@include('partials.loop-depth')
@endforeach
