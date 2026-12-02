@foreach($rows as $row)[@switch($row)
    @case(1)
        one
        @break
    @case(2)
    @case(3)
        two-or-three
        @break
    @case('x')
        ex
    @case(5)
        five-falls
    @default
        default-{{ $row }}
@endswitch]@endforeach|
@switch($mode)
@case('a')
A
@break($skip)
B
@break
@default
D
@endswitch
