x: @auth in @endauth|@auth('admin') admin @elseauth('api') api @else none @endauth|@guest g @elseguest('api') gapi @else notguest @endguest
@can('create') c @endcan @cannot('purge') np @endcannot @canany(['purge', 'create']) any @endcanany
@can('purge') p @elsecan('update', $post['id']) u @else n @endcan
@cannot('create') x @elsecannot('purge') y @endcannot
@canany(['purge']) a @elsecanany(['create']) b @endcanany
@foreach($rows as $row)@can('update', $row['id'])[{{ $row['id'] }}] @else [-] @endcan @endforeach
